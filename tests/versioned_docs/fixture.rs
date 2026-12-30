//! The test authority is independent of Git. Reconstruct objects from the LF
//! recipe and check against the reviewed locks instead of asking Git for pins.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Once,
        atomic::{AtomicUsize, Ordering},
    },
};

const HISTORY: &str = include_str!("../../plans/verification/version-history.json");
const GRANTS: &str = include_str!("../../plans/verification/version-grants.json");
const LOCKS: &str = include_str!("../../plans/verification/version-locks.json");

pub type Files = BTreeMap<String, Vec<u8>>;

fn files(root: &Path) -> Files {
    fn visit(root: &Path, dir: &Path, out: &mut Files) {
        for entry in dir.read_dir().unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, out);
            } else {
                let file = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                out.insert(file, fs::read(path).unwrap());
            }
        }
    }
    let mut output = Files::new();
    if root.exists() {
        visit(root, root, &mut output);
    }
    output
}

pub struct Case {
    pub pair: bool,
    root: PathBuf,
    pub repo: PathBuf,
    pub operator: PathBuf,
    pub selection: Value,
    pub current: Value,
    pub historical: Value,
}

pub fn git(repo: &Path, args: &[&str], bytes: &[u8]) -> String {
    let mut command = Command::new("git");
    command.current_dir(repo).env_clear().args(args);
    for name in ["PATH", "SystemRoot", "WINDIR"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let mut child = command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_ALLOW_PROTOCOL", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "fixture Git command failed");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn history(repo: &Path, format: &str, scope: &str, variant: &str) {
    git(
        repo,
        &[
            "init",
            "--bare",
            "--template=",
            "-q",
            &format!("--object-format={format}"),
        ],
        &[],
    );
    // Git-framed SHA-256 blob digests frozen outside the three fixture files.
    static CHECK: Once = Once::new();
    if format == "sha256" {
        CHECK.call_once(|| {
            for (bytes, pin) in [
                (
                    HISTORY,
                    "5ba05471794991a849cb7759bfa8f06fa5497e5a1d9cd6e2d4c8318bcd5878d0",
                ),
                (
                    GRANTS,
                    "3e3dfa7ab44253a0b52c8d278bbd350bb45a5fb488a00bc261543d9f40a6fab9",
                ),
                (
                    LOCKS,
                    "68f4abb192eb92e1e921aa382c9018e5186c7ac0dee85b04c263f20b88566d0d",
                ),
            ] {
                assert_eq!(
                    git(
                        repo,
                        &["hash-object", "--stdin"],
                        bytes.replace("\r\n", "\n").as_bytes()
                    ),
                    pin
                );
            }
        });
    }
    let recipe: Value = serde_json::from_str(HISTORY).unwrap();
    let identity = recipe["identity"].as_str().unwrap();
    let epoch = recipe["epoch"].as_i64().unwrap();
    let mut stream = String::new();
    for (i, label) in ["v1", "v2"].into_iter().enumerate() {
        let version = &recipe["versions"][label];
        let author = format!(
            "{identity} {} +0000",
            epoch + version["timeOffset"].as_i64().unwrap()
        );
        stream += &format!(
            "commit refs/tags/v2\nmark :{}\nauthor {author}\ncommitter {author}\ndata 3\n{label}\ndeleteall\n",
            i + 1
        );
        let expand = |s: &str| {
            let mut s = s
                .replace("@scope@", scope)
                .replace("@extra@", recipe["extra"][variant].as_str().unwrap());
            for (key, value) in version.as_object().unwrap() {
                if let Some(text) = value.as_str() {
                    s = s.replace(&format!("@{key}@"), text);
                }
            }
            s
        };
        for (path, body) in recipe["files"].as_object().unwrap() {
            if version["second"].is_null() && path.contains("@second@") {
                continue;
            }
            let path = expand(path);
            let body = expand(body.as_str().unwrap());
            stream += &format!("M 100644 inline {path}\ndata {}\n{body}\n", body.len());
        }
        stream += "\n";
    }
    stream += &format!("tag v1\nfrom :1\ntagger {identity} {epoch} +0000\ndata 3\nv1\ndone\n");
    git(repo, &["fast-import", "--quiet"], stream.as_bytes());
}

impl Case {
    pub fn new() -> Self {
        Self::at("sha256", "east", "public", "/", "base")
    }

    pub fn at(format: &str, collection: &str, audience: &str, mount: &str, variant: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "bb-versions-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let repo = root.join("git");
        let operator = root.join("operator");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(&operator).unwrap();
        history(&repo, format, &format!("{collection}-{audience}"), variant);
        let locks: Value = serde_json::from_str(LOCKS).unwrap();
        let grants: Value = serde_json::from_str(GRANTS).unwrap();
        let pair = locks["locks"][format]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| {
                row["collection"] == collection
                    && row["audience"] == audience
                    && row["variant"] == variant
            })
            .unwrap();
        let versions = ["v1", "v2"].map(|label| {
            let mut version = pair[label].clone();
            version["label"] = json!(label);
            version["destination"] = json!(label);
            version["reference"] = locks["versions"][label].clone();
            version["snapshot"] = json!(if label == "v1" { "H1" } else { "H2" });
            version
        });
        let selection = json!({
            "scope":{"collection":collection,"audience":audience,"source":"S1","policy":"P1","mount":mount},
            "format":format, "default":grants["default"], "origin":grants["origin"],
            "agent":true, "versions":versions
        });
        let permissions = |pages: &Value, assets: &Value| {
            json!({
                "grant":pages["grant"], "deny":pages["deny"], "absent":pages["absent"],
                "approvedAssets":assets["approvedAssets"], "deniedAssets":assets["deniedAssets"],
                "enabled":grants["enabled"], "directOnly":grants["directOnly"], "draft":grants["draft"]
            })
        };
        let current = json!({"scope":selection["scope"],"format":format,"versions":versions,
            "policy":permissions(&grants["current"]["S1/P1"],&grants["currentAssets"])});
        let snapshots=[0,1].map(|i|{
            let lock=&versions[i];
            let prior=&grants["historical"][lock["snapshot"].as_str().unwrap()];
            assert_eq!(prior["version"],lock["label"]);
            let mut bindings=Vec::new();
            for (id,paths) in grants["pages"].as_object().unwrap() {
                let mut page=json!({"id":id,"kind":"page","path":paths[i],"alias":grants["aliases"][id]});
                for key in ["styles","diagrams"]{
                    if let Some(ids)=grants[key].get(id) {page[key]=ids.clone();}
                }
                bindings.push(page);
            }
            for (id,paths) in grants["assets"].as_object().unwrap(){
                bindings.push(json!({"id":id,"kind":if id=="diagram" {"diagram"}else{"asset"},"path":paths[i]}));
            }
            json!({"scope":{"collection":collection,"audience":audience,"mount":mount,
                "source":lock["commit"],"policy":lock["snapshot"]},
                "format":format,"lock":lock,"bindings":bindings,"policy":permissions(prior,prior)})
        });
        Self {
            pair: variant == "pair",
            root,
            repo,
            operator,
            selection,
            current,
            historical: json!({"snapshots":snapshots}),
        }
    }

    pub fn authority(&self) -> [Value; 3] {
        [
            self.selection.clone(),
            self.current.clone(),
            self.historical.clone(),
        ]
    }

    pub fn restore(&mut self, baseline: &[Value; 3]) {
        [self.selection, self.current, self.historical] = baseline.clone();
    }

    pub fn revision(&mut self, revision: &str) {
        if revision.starts_with('H') {
            self.selection["versions"][0]["snapshot"] = json!(revision);
            self.current["versions"] = self.selection["versions"].clone();
            self.historical["snapshots"][0]["scope"]["policy"] = json!(revision);
            self.historical["snapshots"][0]["lock"] = self.selection["versions"][0].clone();
        } else {
            self.selection["scope"]["policy"] = json!(revision);
            self.current["scope"] = self.selection["scope"].clone();
        }
    }

    pub fn control(&mut self, name: &str) {
        self.revision(name);
        let grants: Value = serde_json::from_str(GRANTS).unwrap();
        let change = &grants["controls"][name];
        let policy = if change["from"] == "H1" {
            &mut self.historical["snapshots"][0]["policy"]
        } else {
            &mut self.current["policy"]
        };
        let (key, from, to) = match name {
            "H1-A" | "P5" => (
                "moveApprovedAssetToDenied",
                "approvedAssets",
                Some("deniedAssets"),
            ),
            "H1-B" | "P6" => ("disableSurface", "enabled", None),
            "H1-C" => ("moveGrantedRecordToDenied", "grant", Some("deny")),
            _ => unreachable!(),
        };
        let id = &change[key];
        let list = policy[from].as_array_mut().unwrap();
        let index = list.iter().position(|entry| entry == id).unwrap();
        list.remove(index);
        if let Some(to) = to {
            policy[to].as_array_mut().unwrap().push(id.clone());
        }
    }

    pub fn step(&mut self, revision: &str) {
        let grants: Value = serde_json::from_str(GRANTS).unwrap();
        let (source, policy) = revision.split_once('/').unwrap();
        self.selection["scope"]["source"] = json!(source);
        self.selection["scope"]["policy"] = json!(policy);
        self.current["scope"] = self.selection["scope"].clone();
        for field in ["grant", "deny", "absent"] {
            self.current["policy"][field] = grants["current"][revision][field].clone();
        }
    }

    pub fn text(&self, name: &str) -> String {
        fs::read_to_string(self.operator.join("dist/site").join(name)).unwrap()
    }

    pub fn command(&self) -> Command {
        for (name, doc) in [
            ("versions", &self.selection),
            ("current", &self.current),
            ("historical", &self.historical),
        ] {
            let file = self.operator.join(format!("{name}.json"));
            if doc.is_null() {
                if file.exists() {
                    fs::remove_file(file).unwrap();
                }
            } else {
                fs::write(file, doc.to_string()).unwrap();
            }
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_blodbok"));
        command
            .current_dir(&self.root)
            .arg("versions")
            .arg(&self.repo)
            .arg("--policy")
            .arg(&self.operator)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    pub fn invoke(&self) -> Output {
        self.command().output().unwrap()
    }

    pub fn bundle(&self) -> Files {
        files(&self.operator.join("dist"))
    }

    pub fn reject(&self, phase: &str, code: &str) {
        let before = self.bundle();
        let output = self.invoke();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim(),
            format!("blodbok: {phase} {code}")
        );
        assert!(
            self.bundle() == before,
            "failed replacement changed the prior bundle"
        );
        assert!(!self.operator.join(".blodbok-history").exists());
    }

    pub fn accept(&self) {
        self.assert_success(self.invoke());
    }

    pub fn assert_success(&self, output: Output) {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            format!(
                "Built {} versions",
                self.selection["versions"].as_array().unwrap().len()
            )
        );
        assert!(self.operator.join("dist/manifest.json").is_file());
        for version in self.selection["versions"].as_array().unwrap() {
            let label = version["destination"].as_str().unwrap();
            assert!(
                self.operator
                    .join(format!("dist/site/{label}/assets/search.json"))
                    .is_file()
            );
        }
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}
