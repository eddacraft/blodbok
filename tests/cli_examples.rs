//! NEXT-004@1. This process is a counted supervisor double. It observes the
//! private pipe, never launching a fixture or interpreting a document.
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

const CONTROLS: [&str; 16] = [
    "probe",
    "namespaces",
    "no-nesting",
    "no-capabilities",
    "filter",
    "no-network",
    "read-only-root",
    "private-scratch",
    "no-credentials",
    "closed-fds",
    "fixed-stdin",
    "bounded-pipes",
    "monotonic",
    "image-parent",
    "process-tree",
    "scratch-watch",
];

struct Case {
    root: PathBuf,
    selection: Value,
    review: Value,
    attest: Value,
    receipt: Value,
}

fn digest(ch: &str) -> String {
    ch.repeat(64)
}

fn seal(path: &Path) {
    let mut p = path.metadata().unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(path, p).unwrap();
}

fn replace(path: &Path, bytes: impl AsRef<[u8]>) {
    let pending = path.with_added_extension("pending");
    fs::write(&pending, bytes).unwrap();
    // Windows cannot replace a read-only file. Restore the private test
    // file's original writable attributes before moving its replacement in.
    #[cfg(windows)]
    if path.exists() {
        fs::set_permissions(path, pending.metadata().unwrap().permissions()).unwrap();
    }
    seal(&pending);
    fs::rename(pending, path).unwrap();
}

fn blob(modes: &[&str]) -> String {
    let mut body = "# Private title\n\n".to_string();
    for mode in modes {
        body.push_str(&format!("~~~sh verify\nfixture {mode}\n\n~~~\n"));
    }
    body
}

impl Case {
    fn new() -> Self {
        Self::batch(&["print"])
    }

    fn batch(modes: &[&str]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "blodbok-example-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("project/docs")).unwrap();
        fs::create_dir(root.join("operator")).unwrap();
        let scope = json!({"collection":"east","audience":"public","mount":"/","source":"S1","policy":"P1"});
        let blob = blob(modes);
        replace(&root.join("project/docs/index.md"), &blob);
        fs::write(root.join("project/blodbok.toml"), "").unwrap();
        let mut grant = json!({"enabled":true,"current":true,"scope":scope,"revision":"R1","run":digest("a"),"profile":digest("b"),"selection":[]});
        let mut review = json!({"scope":scope,"revision":"R1","run":digest("a"),"profile":digest("b"),
            "tool":digest("c"),"input":digest("d"),"rows":[]});
        for (i, mode) in modes.iter().enumerate() {
            let id = format!("synthetic.{mode}");
            let n = if matches!(*mode, "pair" | "delay") {
                2
            } else {
                1
            };
            grant["selection"].as_array_mut().unwrap().push(json!({
                "record":"home","route":"/","occurrence":i,"id":id,"argv":[mode],"consent":true
            }));
            review["rows"].as_array_mut().unwrap().push(json!({
                "record":"home","route":"/","occurrence":i,"blob":blob,"display":format!("fixture {mode}\n"),
                "id":id,"argv":[mode],"processes":n,"exit":0,"stdout":digest("e"),"stderr":digest("f")
            }));
        }
        let attest = json!({"run":digest("a"),"profile":digest("b"),"tool":digest("c"),"input":digest("d"),
            "timeMs":2000,"combinedBytes":65536,"scratchBytes":1048576,"controls":CONTROLS});
        let receipt = json!({"run":digest("a"),"monitored":1,"reaped":true,
            "scratch":["create","close-write","unmount","watch-removed"],"elapsedMs":20,"bytes":[3,0],
            "hashes":[digest("e"),digest("f")],"exit":0,"outcome":"exited"});
        let c = Self {
            root,
            selection: grant,
            review,
            attest,
            receipt,
        };
        c.inventory(&scope, &["home"], &[]);
        c.build(true);
        c
    }

    fn inventory(&self, scope: &Value, eligible: &[&str], denied: &[&str]) {
        let records: Vec<_> = eligible
            .iter()
            .chain(denied)
            .map(|id| {
                let path = if *id == "home" {
                    "index.md".to_string()
                } else {
                    format!("{id}.md")
                };
                json!({"id":id,"path":path,"policy":scope["policy"]})
            })
            .collect();
        let request = json!({"scope":scope,"records":records});
        let policy = json!({"scope":scope,"eligible":eligible,"denied":denied,"enabled":["query","agent"],"offline":false,"approvedAssets":[]});
        for (file, data) in [("request", request), ("policy", policy)] {
            replace(
                &self.root.join(format!("operator/{file}.json")),
                data.to_string(),
            );
        }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_blodbok"));
        cmd.current_dir(&self.root);
        cmd
    }

    fn build(&self, ok: bool) {
        let output = self
            .command()
            .args(["build", "project", "--policy", "operator"])
            .output()
            .unwrap();
        assert_eq!(output.status.success(), ok, "{output:?}");
        if ok {
            seal(&self.root.join("operator/dist/manifest.json"));
        } else {
            assert_eq!(output.stderr, b"blodbok: E_REPLACE\n");
        }
    }

    fn save(&self) {
        replace(
            &self.root.join("operator/examples.json"),
            self.selection.to_string(),
        );
    }

    fn check(&self, code: &str, starts: usize) -> usize {
        self.save();
        self.observe(code, starts, |_| {})
    }

    // Selection is checked before the review is read. A preflight refusal
    // can close this pipe first, depending on how the two processes run.
    fn send_review(&self, pipe: &mut impl Write) -> bool {
        match pipe.write_all(format!("{}\n", self.review).as_bytes()) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => false,
            Err(e) => panic!("review pipe failed: {e}"),
        }
    }

    fn observe(&self, code: &str, expected: usize, hook: impl Fn(&str)) -> usize {
        let mut child = self
            .command()
            .args(["verify-examples", "project", "--policy", "operator"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdin.take().unwrap();
        let closed = self.selection["enabled"] != false && !self.send_review(&mut pipe);
        if closed {
            assert!(matches!(code, "E_COMMAND" | "E_REVISION"));
            assert_eq!(expected, 0);
        }
        let mut starts = 0;
        let mut probes = 0;
        let mut final_count = None;
        for message in BufReader::new(child.stdout.take().unwrap()).lines() {
            let line = message.unwrap();
            assert!(!closed && final_count.is_none());
            hook(&line);
            if line == "attest" {
                probes += 1;
                assert_eq!((probes, starts), (1, 0));
                writeln!(pipe, "{}", self.attest).unwrap();
            } else if let Some(count) = line.strip_prefix("verified ") {
                final_count = Some(count.parse::<usize>().unwrap());
            } else {
                assert_eq!(probes, 1);
                assert_eq!(line, format!("start {starts}"));
                let mut result = self.receipt.clone();
                result["index"] = json!(starts);
                starts += 1;
                writeln!(pipe, "{result}").unwrap();
            }
        }
        drop(pipe);
        let output = child.wait_with_output().unwrap();
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            if code.is_empty() {
                String::new()
            } else {
                format!("{code}\n")
            }
        );
        assert_eq!(output.status.code(), Some(i32::from(!code.is_empty())));
        assert_eq!(starts, expected);
        assert_eq!(
            final_count,
            (code.is_empty() && self.selection["enabled"] == true).then_some(expected)
        );
        starts
    }

    fn row(&self, name: &str, phase: &str, code: &str, expected: usize) {
        let count = self.check(code, expected);
        let status = if code.is_empty() {
            "accepted".to_owned()
        } else {
            format!("rejected {code}")
        };
        println!("NEXT-004/{name} {status}");
        println!("observation {name} phase={phase} starts={count}");
    }
    fn accept(&self, name: &str) {
        self.row(
            name,
            "complete",
            "",
            self.review["rows"].as_array().unwrap().len(),
        );
    }
    fn refuse(&self, name: &str, code: &str) {
        self.row(name, "preflight", code, 0);
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn cli_unknown() {
    let mut c = Case::new();
    c.accept("unknown-twin");
    let orig = c.selection.clone();
    c.selection["selection"][0]["id"] = json!("unregistered");
    c.refuse("unknown", "E_COMMAND");
    c.selection = orig;
    c.accept("arguments-twin");
    c.selection["selection"][0]["argv"] = json!(["print", "--extra"]);
    c.refuse("arguments", "E_COMMAND");
    for vector in [
        json!(["", "print"]),
        json!(["print", ""]),
        json!(["print; private"]),
        json!([]),
    ] {
        c.selection["selection"][0]["argv"] = vector;
        c.check("E_COMMAND", 0);
    }
}

#[test]
fn cli_authorised() {
    let mut c = Case::new();
    c.accept("authorised");
    c.accept("stale-twin");
    let manifest = c.root.join("operator/dist/manifest.json");
    let current = fs::read_to_string(&manifest).unwrap();
    let stale = current.replacen(r#""source":"S1""#, r#""source":"S0""#, 1);
    assert_ne!(stale, current);
    replace(&manifest, stale);
    c.refuse("stale", "E_REVISION");
    replace(&manifest, current);
    c.check("", 1);
    c.selection["revision"] = json!("R0");
    c.check("E_REVISION", 0);
    c.selection["revision"] = json!("R1");
    for field in ["collection", "audience", "mount", "source", "policy"] {
        let old = c.review["scope"].clone();
        c.review["scope"][field] = json!("obsolete");
        c.check("E_REVISION", 0);
        c.review["scope"] = old;
    }
    c.selection["selection"][0]["consent"] = json!(false);
    c.check("E_REVISION", 0);
    c.selection["selection"][0]["consent"] = json!(true);
    c.selection["current"] = json!(false);
    c.check("E_REVISION", 0);
    c.selection["enabled"] = json!(false);
    c.check("", 0);
}

#[test]
fn cli_changed() {
    let mut c = Case::new();
    c.accept("changed-twin");
    let source = c.root.join("project/docs/index.md");
    let changed = blob(&["print"]).replacen("fixture print", "fixture  print", 1);
    replace(&source, &changed);
    c.build(true);
    c.refuse("changed", "E_EXAMPLE");
    // Even an updated source binding still needs the exact display.
    c.review["rows"][0]["blob"] = json!(changed);
    c.check("E_EXAMPLE", 0);
    for changed in [
        blob(&["print"]).replace("sh verify", "sh"),
        blob(&["print"]).replace("print", "print; private"),
    ] {
        replace(&c.root.join("project/docs/index.md"), &changed);
        c.review["rows"][0]["blob"] = json!(changed);
        c.build(true);
        c.check("E_EXAMPLE", 0);
    }
}

#[test]
fn cli_no_isolation() {
    let mut c = Case::new();
    c.accept("no-isolation-twin");
    let profile = c.attest.clone();
    for i in 0..CONTROLS.len() {
        c.attest = profile.clone();
        c.attest["controls"].as_array_mut().unwrap().remove(i);
        if i == 0 {
            c.refuse("no-isolation", "E_ISOLATION");
        } else {
            c.check("E_ISOLATION", 0);
        }
    }
    for key in ["timeMs", "scratchBytes", "combinedBytes", "profile"] {
        c.attest = profile.clone();
        c.attest.as_object_mut().unwrap().remove(key);
        c.check("E_ISOLATION", 0);
    }
}

#[test]
fn cli_digest() {
    let mut c = Case::new();
    c.accept("digest-twin");
    c.attest["tool"] = json!(digest("1"));
    c.refuse("digest", "E_COMMAND");
    c.attest["tool"] = c.review["tool"].clone();
    c.attest["input"] = json!(digest("1"));
    c.check("E_COMMAND", 0);
    c.attest["input"] = c.review["input"].clone();
    c.selection["profile"] = json!(digest("1"));
    c.check("E_ISOLATION", 0);
}

#[test]
fn cli_batch() {
    let mut c = Case::batch(&["print", "note"]);
    c.accept("batch-twin");
    c.selection["selection"][1]["id"] = json!("unregistered");
    c.refuse("batch", "E_COMMAND");
    c.selection["selection"][1]["id"] = json!("synthetic.print");
    c.review["rows"][1]["id"] = json!("synthetic.print");
    c.check("E_COMMAND", 0);
}

#[test]
fn cli_timeout() {
    let mut c = Case::batch(&["pair"]);
    c.receipt["monitored"] = json!(2);
    c.receipt["elapsedMs"] = json!(1999);
    c.accept("timeout-twin");
    c.receipt["elapsedMs"] = json!(2000);
    c.row("timeout", "execution", "E_TIMEOUT", 1);
    c.receipt["elapsedMs"] = json!(15);
    c.receipt["outcome"] = json!("cancelled");
    c.check("E_CANCELLED", 1);
}

#[test]
fn cli_limit() {
    let mut c = Case::batch(&["cap"]);
    c.receipt["bytes"] = json!([32768, 32768]);
    c.accept("limit-twin");
    c.receipt["bytes"] = json!([32768, 32769]);
    c.row("limit", "capture", "E_LIMIT", 1);
    c.receipt["bytes"] = json!([32768, 32768]);
    c.accept("limit-stdout-twin");
    c.receipt["bytes"] = json!([32769, 32768]);
    c.row("limit-stdout", "capture", "E_LIMIT", 1);
    c.receipt["bytes"] = json!([32768, 32768]);
    c.receipt["outcome"] = json!("E_LIMIT");
    c.receipt["hashes"][0] = json!(digest("0"));
    c.check("E_LIMIT", 1);
}

#[test]
fn cli_exit() {
    let mut c = Case::batch(&["status"]);
    c.receipt["exit"] = json!(7);
    c.review["rows"][0]["exit"] = json!(7);
    c.accept("exit-twin");
    c.review["rows"][0]["exit"] = json!(0);
    c.row("exit", "comparison", "E_EXIT", 1);
}

#[test]
fn cli_mismatch() {
    let mut c = Case::new();
    c.accept("mismatch-twin");
    c.review["rows"][0]["stdout"] = json!(digest("1"));
    c.row("mismatch", "comparison", "E_OUTPUT", 1);
    c.review["rows"][0]["stdout"] = json!(digest("e"));
    c.accept("stderr-twin");
    c.review["rows"][0]["stderr"] = json!(digest("1"));
    c.row("stderr", "comparison", "E_OUTPUT", 1);
}

#[test]
fn cli_cleanup() {
    let mut c = Case::new();
    c.accept("cleanup-twin");
    c.receipt["scratch"].as_array_mut().unwrap().remove(2);
    c.row("cleanup", "teardown", "E_CLEANUP", 1);
    let mut c = Case::batch(&["pair"]);
    c.receipt["monitored"] = json!(2);
    c.accept("child-receipt-twin");
    c.receipt["monitored"] = json!(1);
    c.row("child-receipt", "teardown", "E_CLEANUP", 1);
    c.receipt["monitored"] = json!(2);
    c.receipt["reaped"] = json!(false);
    c.check("E_CLEANUP", 1);
}

#[test]
fn cli_inert() {
    let c = Case::new();
    c.save();
    replace(&c.root.join("operator/registry.json"), c.review.to_string());
    let body = format!(
        "{}\n~~~sh\nfixture print\n~~~\n\n~~~sh verify\nfixture print && echo private\n~~~\n",
        blob(&["print"])
    );
    replace(&c.root.join("project/docs/index.md"), body);
    let mut starts = 0;
    for args in [
        &["build", "project"][..],
        &["check", "project"],
        &["migrate", "project/docs", "import"],
        &["build", "import"],
        &["build", "project", "--policy", "operator"],
    ] {
        let result = c.command().args(args).output().unwrap();
        assert!(result.status.success(), "{result:?}");
        for stream in [&result.stdout, &result.stderr] {
            let text = std::str::from_utf8(stream).unwrap();
            starts += text.lines().filter(|s| s.starts_with("start ")).count();
            assert!(!text.contains("fixture print") && !text.contains("Private title"));
        }
    }
    let mut server = c
        .command()
        .args(["serve", "project", "--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut output = BufReader::new(server.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    let preview = (|| -> std::io::Result<String> {
        let endpoint = line
            .split_whitespace()
            .nth(1)
            .unwrap()
            .trim_start_matches("http://")
            .trim_end_matches('/');
        let mut socket = TcpStream::connect(endpoint)?;
        socket.set_read_timeout(Some(Duration::from_secs(5)))?;
        socket.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
        let mut page = String::new();
        socket.read_to_string(&mut page)?;
        Ok(page)
    })();
    server.kill().unwrap();
    server.wait().unwrap();
    output.read_to_string(&mut line).unwrap();
    starts += line.lines().filter(|s| s.starts_with("start ")).count();
    assert!(preview.unwrap().matches("fixture print").count() >= 3);
    for path in [
        "project/dist/index.html",
        "operator/dist/site/index.html",
        "import/dist/index.html",
    ] {
        let html = fs::read_to_string(c.root.join(path)).unwrap();
        assert!(html.matches("fixture print").count() >= 3);
        assert!(!html.contains("synthetic.print") && !html.contains(&digest("e")));
    }
    assert_eq!(starts, 0);
    println!("NEXT-004/inert accepted");
    println!("observation inert phase=ordinary starts={starts}");
}

#[test]
fn revocation_stops_a_batch_and_discards_success() {
    let c = Case::batch(&["print", "note"]);
    for (when, starts) in [("attest", 0), ("start 0", 1), ("start 1", 2)] {
        c.save();
        c.observe("E_REVISION", starts, |line| {
            if line == when {
                let mut revoked = c.selection.clone();
                revoked["enabled"] = json!(false);
                replace(&c.root.join("operator/examples.json"), revoked.to_string());
            }
        });
        c.check("", 2);
    }
    let mut c = Case::new();
    c.check("", 1);
    c.review["run"] = json!(digest("1"));
    c.attest["run"] = c.review["run"].clone();
    c.check("E_REVISION", 0);
    c.selection["run"] = c.review["run"].clone();
    c.check("E_REVISION", 1);
    c.receipt["run"] = c.review["run"].clone();
    c.check("", 1);
}

#[test]
fn reject_untrusted_documents_and_stale_output() {
    let mut c = Case::new();
    c.check("", 1);
    let path = c.root.join("operator/examples.json");
    let grant = c.selection.to_string();
    for bad in [
        grant.replacen('{', r#"{"current":true,"#, 1),
        grant.replacen('{', r#"{"exec":"private","#, 1),
        "[]".into(),
        grant.replacen(r#""consent":true"#, r#""consent":true,"consent":true"#, 1),
    ] {
        replace(&path, bad);
        c.observe("E_COMMAND", 0, |_| {});
    }
    let unsealed = c.root.join("operator/open");
    fs::write(&unsealed, &grant).unwrap();
    fs::rename(&path, c.root.join("operator/saved")).unwrap();
    fs::rename(&unsealed, &path).unwrap();
    c.observe("E_REVISION", 0, |_| {});
    #[cfg(unix)]
    {
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink("saved", &path).unwrap();
        c.observe("E_REVISION", 0, |_| {});
    }
    c.check("", 1);
    c.review["rows"][0]["path"] = json!("/private");
    c.check("E_COMMAND", 0);
    c.review["rows"][0].as_object_mut().unwrap().remove("path");
    c.check("", 1);
    for file in ["manifest.json", "site/index.html"] {
        let path = c.root.join("operator/dist").join(file);
        let bytes = fs::read(&path).unwrap();
        replace(&path, b"stale");
        c.check("E_REVISION", 0);
        replace(&path, bytes);
        c.check("", 1);
    }
    for marker in [".blodbok-building", ".blodbok-previous"] {
        let path = c.root.join("operator").join(marker);
        fs::create_dir(&path).unwrap();
        c.check("E_REVISION", 0);
        fs::remove_dir(path).unwrap();
        c.check("", 1);
    }
}

impl Case {
    fn select(&mut self, scope: &Value, ids: &[&str]) {
        let mount = scope["mount"].as_str().unwrap();
        self.selection["scope"] = scope.clone();
        self.review["scope"] = scope.clone();
        let mut choices = vec![];
        let mut rows = vec![];
        for id in ids {
            let route = if *id == "home" {
                mount.to_owned()
            } else {
                format!("{mount}{id}/")
            };
            let choice = json!({"record":id,"route":route,"occurrence":0,"id":format!("synthetic.{id}"),
                              "argv":["print"],"consent":true});
            let mut row = choice.clone();
            row.as_object_mut().unwrap().remove("consent");
            row["blob"] = json!(blob(&["print"]));
            row["display"] = json!("fixture print\n");
            row["processes"] = json!(1);
            row["exit"] = json!(0);
            row["stdout"] = json!(digest("e"));
            row["stderr"] = json!(digest("f"));
            rows.push(row);
            choices.push(choice);
        }
        self.selection["selection"] = json!(choices);
        self.review["rows"] = json!(rows);
    }
}

#[test]
fn scope_transitions_never_reuse_a_warm_result() {
    let fixture: Value =
        serde_json::from_str(include_str!("../plans/verification/publication.json")).unwrap();
    let mut scopes = 0;
    for collection in fixture["collections"].as_array().unwrap() {
        for audience in fixture["audiences"].as_array().unwrap() {
            for mount in fixture["mounts"].as_array().unwrap() {
                let mut c = Case::new();
                let mut scope = json!({"collection":collection,"audience":audience,"mount":mount,
                    "source":"S1","policy":"P1"});
                let first = c.root.join("project/docs/first.md");
                let second = c.root.join("project/docs/second.md");
                let manifest = c.root.join("operator/dist/manifest.json");
                let all = ["home", "first", "second"];
                for file in [&first, &second] {
                    replace(file, blob(&["print"]));
                }
                c.inventory(&scope, &all, &[]);
                c.select(&scope, &all);
                c.build(true);
                c.check("", 3);
                let initial = fs::read(&manifest).unwrap();
                c.build(true);
                assert_eq!(fs::read(&manifest).unwrap(), initial);
                c.check("", 3);

                // Removing the file leaves its inventory entry absent.
                fs::rename(&second, c.root.join("removed")).unwrap();
                scope["source"] = json!("S2");
                c.inventory(&scope, &all, &[]);
                c.build(true);
                c.check("E_REVISION", 0);
                c.select(&scope, &all);
                c.check("E_REVISION", 0);
                c.select(&scope, &all[..2]);
                c.check("", 2);
                let current = fs::read(&manifest).unwrap();
                replace(&manifest, initial);
                c.check("E_REVISION", 0);
                replace(&manifest, current);
                c.check("", 2);

                scope["policy"] = json!("P2");
                c.inventory(&scope, &["home", "second"], &["first"]);
                c.build(true);
                c.check("E_REVISION", 0);
                c.select(&scope, &all[..2]);
                c.check("E_REVISION", 0);
                c.select(&scope, &["home"]);
                c.check("", 1);
                let previous = fs::read(&manifest).unwrap();
                scope["policy"] = json!("P3");
                c.inventory(&scope, &["second"], &["home", "first"]);
                let interruption = c.root.join("operator/.blodbok-building");
                fs::create_dir(&interruption).unwrap();
                c.build(false);
                assert_eq!(fs::read(&manifest).unwrap(), previous);
                c.check("E_REVISION", 0);
                fs::remove_dir(interruption).unwrap();
                c.select(&scope, &["home"]);
                c.check("E_REVISION", 0);
                c.build(true);
                c.check("E_REVISION", 0);
                c.selection["enabled"] = json!(false);
                c.check("", 0);
                scopes += 1;
            }
        }
    }
    assert_eq!(scopes, 12);
}

#[test]
fn grants_and_location_are_independent_of_display() {
    let mut c = Case::new();
    let source = c.root.join("project/docs/index.md");
    for flag in ["unlisted", "draft"] {
        let text = format!("---\n{flag}: true\n---\n{}", blob(&["print"]));
        replace(&source, &text);
        c.review["rows"][0]["blob"] = json!(text);
        c.build(true);
        c.check("E_REVISION", 0);
    }
    let mut c = Case::new();
    c.check("", 1);
    for (key, value) in [
        ("record", json!("unknown")),
        ("route", json!("/old/")),
        ("occurrence", json!(1)),
    ] {
        let original = c.selection["selection"][0][key].clone();
        c.selection["selection"][0][key] = value.clone();
        c.check("E_REVISION", 0);
        c.review["rows"][0][key] = value;
        c.check(
            if key == "occurrence" {
                "E_EXAMPLE"
            } else {
                "E_REVISION"
            },
            0,
        );
        c.review["rows"][0][key] = original.clone();
        c.selection["selection"][0][key] = original;
    }
}

#[test]
fn no_supervisor_discloses_nothing() {
    let c = Case::new();
    c.save();
    let out = c
        .command()
        .args(["verify-examples", "project", "--policy", "operator"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, b"E_ISOLATION\n");
}

#[test]
fn independent_failure_codes_survive_teardown() {
    let mut c = Case::new();
    c.receipt["exit"] = json!(7);
    c.receipt["hashes"] = json!([digest("1"), digest("2")]);
    c.check("E_EXIT\nE_OUTPUT", 1);
    c.receipt["reaped"] = json!(false);
    c.check("E_EXIT\nE_OUTPUT\nE_CLEANUP", 1);
    // Truncated or cancelled streams are never compared with complete ones.
    c.receipt["outcome"] = json!("E_TIMEOUT");
    c.check("E_TIMEOUT\nE_CLEANUP", 1);
    c.receipt["outcome"] = json!("E_LIMIT");
    c.check("E_LIMIT\nE_CLEANUP", 1);
    c.receipt["elapsedMs"] = json!(2000);
    c.check("E_TIMEOUT\nE_LIMIT\nE_CLEANUP", 1);
    c.receipt["elapsedMs"] = json!(10);
    c.receipt["outcome"] = json!("cancelled");
    c.check("E_CANCELLED\nE_CLEANUP", 1);
    c.attest["tool"] = json!(digest("0"));
    c.attest["controls"] = json!([]);
    c.check("E_COMMAND\nE_ISOLATION", 0);
}

#[test]
fn refusal_can_close_input_before_the_review_arrives() {
    let c = Case::new();
    replace(&c.root.join("operator/examples.json"), b"[]");
    let output = c
        .command()
        .args(["verify-examples", "project", "--policy", "operator"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, b"E_COMMAND\n");
    assert!(output.stdout.is_empty());

    // Another process can still hold a pipe reader after the child exits.
    // Exercise the supervisor's late write independently of that timing.
    struct ClosedPipe;

    impl Write for ClosedPipe {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    assert!(!c.send_review(&mut ClosedPipe));
}
