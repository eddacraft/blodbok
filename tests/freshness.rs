//! NEXT-003@1. Supply only synthetic operator inputs to the real CLI.
//! Keep decision tables and observed private data out of diagnostics.
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

fn oracle() -> Value {
    serde_json::from_str(include_str!("../plans/verification/freshness-oracle.json")).unwrap()
}

struct Case {
    root: PathBuf,
    project: PathBuf,
    operator: PathBuf,
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Case {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "blodbok-fresh-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let project = root.join("project");
        let operator = root.join("operator");
        fs::create_dir_all(project.join("docs")).unwrap();
        fs::create_dir(&operator).unwrap();
        let case = Self {
            root,
            project,
            operator,
        };
        case.git(&["init", "-q"]);
        fs::write(
            case.project.join("docs/index.md"),
            "# Private title\n\nPrivate snippet\n",
        )
        .unwrap();
        fs::write(case.project.join("private path.txt"), "original").unwrap();
        case
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.project)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root.join("no-config"))
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "Git fixture failed");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "fixture"]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn write(&self, name: &str, data: &Value) {
        fs::write(self.operator.join(name), data.to_string()).unwrap();
    }

    fn invoke(&self, action: &str, options: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_blodbok"))
            .arg(action)
            .arg(&self.project)
            .arg("--policy")
            .arg(&self.operator)
            .args(options)
            .output()
            .unwrap()
    }

    fn build(&self, source: &str) -> Value {
        let scope = json!({
            "source": source, "collection": "east", "audience": "licensed",
            "policy": "P1", "mount": "/"
        });
        self.write(
            "request.json",
            &json!({
                "scope": scope, "records": [{"id":"private-id","path":"index.md","policy":"P1"}]
            }),
        );
        self.write(
            "policy.json",
            &json!({
                "scope": scope, "eligible": ["private-id"], "denied": [],
                "approvedAssets": [], "offline": false, "enabled": []
            }),
        );
        let output = self.invoke("build", &[]);
        assert!(output.status.success() && output.stderr.is_empty());
        scope
    }
}

fn check_rows(name: &str) {
    let table = oracle();
    let mut seen = false;
    for row in table["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row[0] == name)
    {
        seen = true;
        let mut case = Case::new();
        let mut reviewed = case.commit();
        let tracked = case.project.join("private path.txt");
        let source = match row[1].as_str().unwrap() {
            "equal" | "disabled-age" | "restricted" => reviewed.clone(),
            "rename" => {
                fs::rename(tracked, case.project.join("other.txt")).unwrap();
                case.commit()
            }
            "delete" => {
                fs::remove_file(tracked).unwrap();
                case.commit()
            }
            "outside" => {
                fs::write(case.project.join("private path.txt.bak"), "edited").unwrap();
                case.commit()
            }
            "modify" => {
                fs::write(tracked, "edited").unwrap();
                case.commit()
            }
            "shallow" => {
                fs::write(case.project.join("other.txt"), "unrelated").unwrap();
                let source = case.commit();
                case.git(&["clone", "-q", "--depth=1", "--no-local", ".", "../shallow"]);
                case.project = case.root.join("shallow");
                assert!(case.git(&["rev-list", "--count", "HEAD"]) == "1");
                source
            }
            "disconnected" => {
                let original = reviewed;
                reviewed = case.git(&["commit-tree", "HEAD^{tree}", "-m", "disconnected"]);
                original
            }
            _ => panic!("unhandled decision row"),
        };
        let scope = case.build(&source);
        let record = json!({"id":"private-id","paths":["private path.txt"],"reviewed":reviewed,
            "reviewedAt":table["reviewedAt"],"intervalDays":table["intervalDays"]});
        let mut review = json!({"scope":scope,"now":row[2],"records":[record]});
        if row[1] == "disabled-age" {
            review["records"][0]
                .as_object_mut()
                .unwrap()
                .remove("intervalDays");
        }
        case.write("review.json", &review);
        review["kind"] = json!("freshness");
        review["records"][0]["drift"] = row[3].clone();
        review["records"][0]["age"] = row[4].clone();
        review["records"][0]["current"] = row[5].clone();

        let mut summary = json!({"total":1,"current":u8::from(row[5]==true),
            "drift":{"unchanged":0,"changed":0,"unknown":0},
            "age":{"within-interval":0,"overdue":0,"no-interval":0,"unknown":0}});
        summary["drift"][row[3].as_str().unwrap()] = json!(1);
        summary["age"][row[4].as_str().unwrap()] = json!(1);
        let d = &summary["drift"];
        let a = &summary["age"];
        let human = format!(
            "{} of 1 current\nDrift  unchanged {}  changed {}  unknown {}\nAge  within-interval {}  overdue {}  no-interval {}  unknown {}\n",
            summary["current"],
            d["unchanged"],
            d["changed"],
            d["unknown"],
            a["within-interval"],
            a["overdue"],
            a["no-interval"],
            a["unknown"]
        );

        for (args, exit) in [
            (&[][..], 6),
            (&["--json"], 6),
            (&["--strict"], 7),
            (&["--strict", "--json"], 7),
        ] {
            let output = case.invoke("freshness", args);
            assert_eq!(
                output.status.code(),
                Some(row[exit].as_i64().unwrap() as i32),
                "NEXT-003@1 {name}"
            );
            assert!(output.stderr.is_empty());
            if args.contains(&"--json") {
                assert!(output.stdout == format!("{summary}\n").as_bytes());
            } else {
                assert!(output.stdout == human.as_bytes());
            }
            let report = fs::read(case.operator.join("freshness.json")).unwrap();
            assert!(serde_json::from_slice::<Value>(&report).unwrap() == review);
        }
    }
    assert!(seen);
}

#[test]
fn next_003_clean() {
    check_rows("clean");
}

#[test]
fn next_003_due() {
    check_rows("due");
}

#[test]
fn next_003_clock() {
    check_rows("clock");
}

#[test]
fn next_003_no_interval() {
    check_rows("no-interval");
}

#[test]
fn next_003_edit() {
    check_rows("edit");
}

#[test]
fn next_003_no_history() {
    check_rows("no-history");
}

#[test]
fn next_003_diverged() {
    check_rows("diverged");
}

#[test]
fn next_003_rename() {
    check_rows("rename");
}

#[test]
fn next_003_unrelated() {
    check_rows("unrelated");
}

#[test]
fn next_003_both() {
    check_rows("both");
}

#[test]
fn next_003_report() {
    check_rows("report");
}

#[test]
fn next_003_changed_clock() {
    check_rows("changed-clock");
}

#[test]
fn next_003_multiple_paths() {
    let case = Case::new();
    let reviewed = case.commit();
    fs::write(case.project.join("private path.txt"), "edited").unwrap();
    let scope = case.build(&case.commit());
    for (paths, expected) in [
        (json!(["absent.txt"]), "unknown"),
        (json!(["docs"]), "unknown"),
        (json!(["docs/index.md", "absent.txt"]), "unknown"),
        (json!(["absent.txt", "private path.txt"]), "changed"),
        (json!(["private path.txt", "absent.txt"]), "changed"),
    ] {
        case.write(
            "review.json",
            &json!({"scope":scope,"records":[{
                "id":"private-id","reviewed":reviewed,"reviewedAt":0,"paths":paths
            }]}),
        );
        let output = case.invoke("freshness", &["--strict"]);
        assert_eq!(output.status.code(), Some(1));
        let report: Value =
            serde_json::from_slice(&fs::read(case.operator.join("freshness.json")).unwrap())
                .unwrap();
        assert!(report["records"][0]["drift"] == expected);
    }
}

fn fixture() -> Value {
    serde_json::from_str(include_str!("../plans/verification/publication.json")).unwrap()
}

fn page(record: &Value) -> String {
    match record["route"].as_str().unwrap().trim_matches('/') {
        "" => "index.md".into(),
        route => format!("{route}.md"),
    }
}

impl Case {
    fn publication(&self, collection: &str, audience: &str, mount: &str) -> Value {
        let fixture = fixture();
        let docs = self.project.join("docs");
        let marker = format!("PRIVATE_{collection}_{audience}");
        for (id, record) in fixture["records"].as_object().unwrap() {
            if record["present"] == false {
                continue;
            }
            let flag = match record["visibility"].as_str() {
                Some(value) => format!("{value}: true\n"),
                None if record["claimsPermission"] == true => "permission: true\n".into(),
                None => String::new(),
            };
            let text = record["text"].as_str().unwrap_or_default();
            let mut body = format!("---\ntitle: {marker}_{id}\n{flag}---\n{text}\n");
            match id.as_str() {
                "home" => {
                    body.push_str("\n## Same\n\n## Same\n\n![Figure](./illustration.svg)\n");
                    body.push_str("\n```mermaid\nflowchart TD\nA --> B\n```\n");
                }
                "draft" => body.push_str("\n![Figure](unused.svg)\n"),
                "denied" => body.push_str("\n![Figure](held.svg)\n"),
                _ => (),
            }
            fs::write(docs.join(page(record)), body).unwrap();
        }
        fs::create_dir(docs.join("fonts")).unwrap();
        fs::write(docs.join("fonts/regular.woff2"), &marker).unwrap();
        fs::write(
            docs.join("theme.css"),
            "@font-face{font-family:F;src:url(\"fonts/regular.woff2\")}",
        )
        .unwrap();
        for id in ["illustration.svg", "unused.svg", "held.svg", "orphan.svg"] {
            fs::write(
                docs.join(id),
                format!("<svg><title>{marker}_{id}</title></svg>"),
            )
            .unwrap();
        }
        json!({"source":self.commit(),"collection":collection,"audience":audience,"policy":"P1","mount":mount})
    }

    fn inputs(&self, scope: &Value, selected: &[&str]) -> Value {
        let fixture = fixture();
        let policies = &fixture["operatorPolicy"];
        let mut policy = policies["P1"].clone();
        let mut revision = &scope["policy"];
        while revision != "P1" {
            let change = &policies[revision.as_str().unwrap()];
            for id in change["revoke"].as_array().unwrap() {
                policy["eligible"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|item| item != id);
                policy["denied"].as_array_mut().unwrap().push(id.clone());
            }
            revision = &change["parent"];
        }
        policy["scope"] = scope.clone();
        policy["enabled"] = json!(["embeddedSource", "navigation", "search", "query", "agent"]);
        policy["styles"] = json!({"home":["theme.css"]});
        policy["diagrams"] = json!({"home":["diagram.svg"]});
        self.write("policy.json", &policy);
        let inventory: Vec<_> = fixture["records"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, record)| json!({"id":id,"path":page(record),"policy":scope["policy"]}))
            .collect();
        self.write("request.json", &json!({"scope":scope,"records":inventory}));
        let records: Vec<_> = selected
            .iter()
            .map(|id| {
                json!({
                    "id": id, "paths": ["private path.txt"], "reviewed": scope["source"],
                    "reviewedAt": 1704067200, "intervalDays": 7
                })
            })
            .collect();
        let review = json!({"scope":scope,"now":1704153600,"records":records});
        self.write("review.json", &review);
        review
    }

    fn report(&self) -> PathBuf {
        self.operator.join("freshness.json")
    }

    fn accepted(&self, review: &Value) -> Vec<u8> {
        let output = self.invoke("freshness", &["--json", "--strict"]);
        assert!(output.status.success() && output.stderr.is_empty());
        let n = review["records"].as_array().unwrap().len();
        let summary = json!({"total":n,"current":n,
            "drift":{"unchanged":n,"changed":0,"unknown":0},
            "age":{"within-interval":n,"overdue":0,"no-interval":0,"unknown":0}});
        assert!(output.stdout == format!("{summary}\n").as_bytes());
        let mut expected = review.clone();
        expected["kind"] = json!("freshness");
        let records = expected["records"].as_array_mut().unwrap();
        records.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        for record in records {
            record["drift"] = json!("unchanged");
            record["age"] = json!("within-interval");
            record["current"] = json!(true);
        }
        let bytes = fs::read(self.report()).unwrap();
        assert!(serde_json::from_slice::<Value>(&bytes).unwrap() == expected);
        bytes
    }

    fn refused(&self, code: &str) -> String {
        let mut observed = String::new();
        for args in [&[][..], &["--strict", "--json"]] {
            let output = self.invoke("freshness", args);
            observed = reason(&output, 2, code);
            assert!(!self.report().symlink_metadata().is_ok_and(|m| m.is_file()));
        }
        observed
    }
}

fn reason(output: &Output, exit: i32, expected: &str) -> String {
    assert_eq!(output.status.code(), Some(exit));
    assert!(output.stdout.is_empty());
    assert!(output.stderr == format!("blodbok: {expected}\n").as_bytes());
    std::str::from_utf8(&output.stderr)
        .unwrap()
        .trim()
        .strip_prefix("blodbok: ")
        .unwrap()
        .to_owned()
}

fn rejection(name: &str, observed: &str) {
    let controls: Value = serde_json::from_str(include_str!(
        "../plans/verification/freshness-controls.json"
    ))
    .unwrap();
    let control = controls["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row[0] == name)
        .unwrap();
    assert!(control[4] == observed);
    println!("NEXT-003/{name} rejected {observed}");
}

#[test]
fn next_003_controls() {
    let case = Case::new();
    let scope = case.publication("east", "licensed", "/manual/");
    let selected = case.inputs(&scope, &["home"]);
    assert!(case.invoke("build", &[]).status.success());
    case.accepted(&selected);
    println!("NEXT-003/selected accepted");
    for (name, id) in [
        ("denied", "denied"),
        ("removed", "removed"),
        ("direct", "link"),
        ("draft", "draft"),
    ] {
        let mut data = selected.clone();
        data["records"][0]["id"] = json!(id);
        case.write("review.json", &data);
        rejection(name, &case.refused("E_POLICY"));
    }
    fs::remove_file(case.operator.join("review.json")).unwrap();
    rejection("missing-review", &case.refused("E_POLICY"));
    case.write("review.json", &selected);
    fs::create_dir(case.report()).unwrap();
    rejection("invalid-target", &case.refused("E_REPORT"));
    fs::remove_dir(case.report()).unwrap();

    let manifest = case.operator.join("dist/manifest.json");
    let original = fs::read(&manifest).unwrap();
    let altered = String::from_utf8(original.clone()).unwrap().replacen(
        "\"reason\":\"listed\"",
        "\"reason\":\"direct-only\"",
        1,
    );
    assert!(altered.as_bytes() != original);
    fs::write(&manifest, altered).unwrap();
    rejection("tampered", &case.refused("E_REVISION"));

    let mut incomplete: Value = serde_json::from_slice(&original).unwrap();
    assert!(
        incomplete["assets"]
            .as_object_mut()
            .unwrap()
            .remove("fonts/regular.woff2")
            .is_some()
    );
    case.write("dist/manifest.json", &incomplete);
    case.refused("E_REVISION");
    fs::remove_file(&manifest).unwrap();
    case.refused("E_REVISION");
    fs::write(&manifest, &original).unwrap();

    for (field, value) in [
        ("policy", "P2"),
        ("mount", "/"),
        ("audience", "public"),
        ("collection", "west"),
        (
            "source",
            &"0".repeat(scope["source"].as_str().unwrap().len()),
        ),
    ] {
        let mut data = selected.clone();
        data["scope"][field] = json!(value);
        case.write("review.json", &data);
        let observed = case.refused("E_REVISION");
        if field == "policy" {
            rejection("mismatched-scope", &observed);
        }
    }
    let mut invalid = selected.clone();
    invalid["records"][0]["reviewed"] = json!("HEAD");
    case.write("review.json", &invalid);
    rejection("invalid-pin", &case.refused("E_POLICY"));
    invalid["records"][0]["reviewed"] = json!(case.git(&["rev-parse", "HEAD^{tree}"]));
    case.write("review.json", &invalid);
    case.refused("E_POLICY");

    for paths in [
        json!([]),
        json!(["../private"]),
        json!(["/private"]),
        json!(["a//b"]),
        json!(["a/./b"]),
        json!(["a\\b"]),
        json!(["a\nb"]),
        json!(["a", "a"]),
    ] {
        let mut data = selected.clone();
        data["records"][0]["paths"] = paths;
        case.write("review.json", &data);
        case.refused("E_POLICY");
    }
    for ids in [&["home", "home"], &["home", "denied"], &["home", "unknown"]] {
        case.inputs(&scope, ids);
        case.refused("E_POLICY");
    }
    let disabled = case.inputs(&scope, &[]);
    case.accepted(&disabled);

    case.write("review.json", &selected);
    case.accepted(&selected);
    fs::write(case.project.join("other"), "new").unwrap();
    case.commit();
    case.refused("E_REVISION");
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut result = BTreeMap::new();
    for item in fs::read_dir(root).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            result.extend(tree(&path));
        } else {
            result.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    result
}

#[test]
fn next_003_agent_assets_stay_read_only() {
    // The H1 is consumed by the page title. Only the agent export retains
    // this image when embedded source is disabled.
    let case = Case::new();
    let docs = case.project.join("docs");
    fs::write(docs.join("heading.svg"), "<svg></svg>").unwrap();
    fs::write(
        docs.join("index.md"),
        "# ![Logo](heading.svg) Guide\n\nText\n",
    )
    .unwrap();
    let scope = json!({"source":case.commit(),"collection":"east","audience":"licensed",
        "policy":"P1","mount":"/manual/"});
    let mut request = json!({"scope":scope,"agent":true,
        "records":[{"id":"private-id","path":"index.md","policy":"P1"}]});
    case.write("request.json", &request);
    case.write(
        "policy.json",
        &json!({"scope":scope,"eligible":["private-id"],"denied":[],
        "approvedAssets":["heading.svg"],"offline":false,"enabled":["agent"]}),
    );
    let review = json!({"scope":scope,"now":1,"records":[{"id":"private-id",
        "paths":["docs/index.md"],"reviewed":scope["source"],"reviewedAt":0,"intervalDays":1}]});
    case.write("review.json", &review);
    assert!(case.invoke("build", &[]).status.success());
    let dist = case.operator.join("dist");
    let files = tree(&dist);
    assert!(dist.join("site/llms.txt").is_file());
    assert!(dist.join("site/assets/media/heading.svg").is_file());
    case.accepted(&review);
    assert!(tree(&dist) == files);

    request["agent"] = json!(false);
    case.write("request.json", &request);
    case.refused("E_REVISION");
    assert!(tree(&dist) == files);
    assert!(case.invoke("build", &[]).status.success());
    assert!(!dist.join("site/assets/media/heading.svg").exists());
    assert!(!dist.join("site/llms.txt").exists());
    case.accepted(&review);
}

#[test]
fn next_003_replacement() {
    let fixture = fixture();
    let strings = |key: &str| {
        fixture[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
    };
    let mut cases = Vec::new();
    for collection in strings("collections") {
        for audience in strings("audiences") {
            for mount in strings("mounts") {
                let case = Case::new();
                let scope = case.publication(collection, audience, mount);
                cases.push((case, scope));
            }
        }
    }
    assert_eq!(cases.len(), 12);
    let mut warm = vec![None; cases.len()];
    let decisions = oracle();
    // Operator choices are independent of the expected report's ID order.
    let selections: &[&[&str]] = &[
        &["second", "home", "first"],
        &["second", "home", "first"],
        &["home", "first"],
        &["home"],
        &[],
    ];
    for (n, step) in decisions["steps"].as_array().unwrap().iter().enumerate() {
        assert!(
            step[0] == fixture["changes"][n]["source"]
                && step[1] == fixture["changes"][n]["policy"]
        );
        for (i, (case, scope)) in cases.iter_mut().enumerate() {
            if let Some(previous) = &warm[i] {
                assert!(&fs::read(case.report()).unwrap() == previous);
            }
            if n == 2 {
                fs::remove_file(case.project.join("docs/two.md")).unwrap();
                scope["source"] = json!(case.commit());
            }
            scope["policy"] = step[1].clone();
            let review = case.inputs(scope, selections[n]);
            let dist = case.operator.join("dist");
            let before = (n != 0).then(|| tree(&dist));
            if n >= 2 {
                if n == 4 {
                    let staging = case.operator.join(".blodbok-building");
                    fs::create_dir(&staging).unwrap();
                    let output = case.invoke("build", &[]);
                    fs::remove_dir(staging).unwrap();
                    let observed = reason(&output, 1, "E_REPLACE");
                    assert!(before.as_ref() == Some(&tree(&dist)));
                    if i == 0 {
                        rejection("replacement", &observed);
                    }
                }
                let observed = case.refused("E_REVISION");
                assert!(!case.report().exists() && before.as_ref() == Some(&tree(&dist)));
                if n == 4 && i == 0 {
                    rejection("stale", &observed);
                }
            }
            let built = case.invoke("build", &[]);
            assert!(built.status.success() && built.stderr.is_empty());
            let bundle = tree(&dist);
            let bytes = case.accepted(&review);
            assert!(bundle == tree(&dist));
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            let ids: Vec<_> = result["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| &r["id"])
                .collect();
            assert!(json!(ids) == step[2]);
            if n == 1 {
                assert!(before.as_ref() == Some(&bundle) && warm[i].as_ref() == Some(&bytes));
            }
            if n == 4 && i == 0 {
                println!("NEXT-003/replacement-twin accepted");
                println!("NEXT-003/stale-twin accepted");
            }
            warm[i] = Some(bytes);
        }
        for ((case, _), expected) in cases.iter().zip(&warm) {
            assert!(Some(fs::read(case.report()).unwrap()) == *expected);
        }
    }
}

#[test]
fn next_003_object_schema() {
    let case = Case::new();
    let head = case.commit();
    let scope = case.build(&head);
    let record = json!({"id":"private-id","paths":["private path.txt"],
        "reviewed":head,"reviewedAt":0,"intervalDays":1});
    let review = json!({"scope":scope,"now":86400,"records":[record]});
    let fields = json!(["east", "licensed", "P1", head, "/"]);
    let mut positional = review.clone();
    positional["scope"] = fields.clone();
    for malformed in [
        json!([scope, 86400, [record]]),
        positional,
        json!({"scope":scope,"now":86400,"records":[["private-id",["private path.txt"],head,0,1]]}),
    ] {
        case.write("review.json", &malformed);
        case.refused("E_POLICY");
    }
    case.write("review.json", &review);
    for (name, bad) in [
        (
            "request.json",
            json!([scope,[{"id":"private-id","path":"index.md","policy":"P1"}],false,true]),
        ),
        (
            "request.json",
            json!({"scope":scope,"records":[["private-id","index.md","P1"]]}),
        ),
        (
            "policy.json",
            json!([scope, ["private-id"], [], [], [], false, []]),
        ),
    ] {
        let original = fs::read(case.operator.join(name)).unwrap();
        let mut nested: Value = serde_json::from_slice(&original).unwrap();
        nested["scope"] = fields.clone();
        for data in [bad, nested] {
            case.write(name, &data);
            case.refused("E_POLICY");
        }
        fs::write(case.operator.join(name), original).unwrap();
    }
    // A second occurrence of the same field must not replace the first.
    let duplicate = review
        .to_string()
        .replace("\"now\":86400", "\"now\":86400,\"now\":0");
    fs::write(case.operator.join("review.json"), duplicate).unwrap();
    case.refused("E_POLICY");
}

#[test]
fn next_003_interval_and_pin() {
    let case = Case::new();
    let head = case.commit();
    let scope = case.build(&head);
    let mut review = json!({"scope":scope,"now":86400,"records":[{"id":"private-id",
        "paths":["private path.txt"],"reviewed":head,"reviewedAt":0,"intervalDays":1}]});
    case.write("review.json", &review);
    assert_eq!(
        case.invoke("freshness", &["--strict"]).status.code(),
        Some(1)
    );
    assert!(case.report().is_file());
    for invalid in [Value::Null, json!(0)] {
        review["records"][0]["intervalDays"] = invalid;
        case.write("review.json", &review);
        case.refused("E_POLICY");
    }
    review["records"][0]
        .as_object_mut()
        .unwrap()
        .remove("intervalDays");
    case.write("review.json", &review);
    assert!(case.invoke("freshness", &["--strict"]).status.success());
    review["scope"]["source"] = json!("HEAD");
    case.write("review.json", &review);
    case.refused("E_POLICY");
}

#[test]
fn next_003_unreadable_current_tree() {
    let case = Case::new();
    let ancestor = case.commit();
    fs::write(case.project.join("new.txt"), "added").unwrap();
    let scope = case.build(&case.commit());
    let tree = case.git(&["rev-parse", "HEAD^{tree}"]);
    let object = case
        .project
        .join(".git/objects")
        .join(&tree[..2])
        .join(&tree[2..]);
    let held = case.root.join("held-tree");
    let record = json!({"id":"private-id","paths":["new.txt"],"reviewed":ancestor,"reviewedAt":0});
    for records in [json!([]), json!([record])] {
        case.write("review.json", &json!({"scope":scope,"records":records}));
        assert!(case.invoke("freshness", &[]).status.success());
        assert!(case.report().is_file());
        fs::rename(&object, &held).unwrap();
        case.refused("E_HISTORY");
        fs::rename(&held, &object).unwrap();
    }
}

#[test]
fn next_003_unreadable_subtree_is_independent_of_path_order() {
    let case = Case::new();
    let ancestor = case.commit();
    fs::write(case.project.join("private path.txt"), "changed").unwrap();
    fs::write(case.project.join("docs/index.md"), "# Updated\n").unwrap();
    let scope = case.build(&case.commit());
    let tree = case.git(&["rev-parse", "HEAD:docs"]);
    let object = case
        .project
        .join(".git/objects")
        .join(&tree[..2])
        .join(&tree[2..]);
    let held = case.root.join("held-subtree");
    for paths in [
        ["private path.txt", "docs/index.md"],
        ["docs/index.md", "private path.txt"],
    ] {
        case.write(
            "review.json",
            &json!({"scope":scope,"records":[{"id":"private-id",
            "paths":paths,"reviewed":ancestor,"reviewedAt":0}]}),
        );
        assert_eq!(
            case.invoke("freshness", &["--strict"]).status.code(),
            Some(1)
        );
        assert!(case.report().is_file());
        fs::rename(&object, &held).unwrap();
        case.refused("E_HISTORY");
        fs::rename(&held, &object).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn next_003_literal_colon() {
    let case = Case::new();
    fs::write(case.project.join("1:literal"), "tracked").unwrap();
    let head = case.commit();
    let scope = case.build(&head);
    for path in ["1:literal", "C:/file", "c:file"] {
        case.write(
            "review.json",
            &json!({"scope":scope,"records":[{"id":"private-id",
            "paths":[path],"reviewed":head,"reviewedAt":0}]}),
        );
        if path == "1:literal" {
            assert!(case.invoke("freshness", &["--strict"]).status.success());
        } else {
            case.refused("E_POLICY");
        }
    }
}

#[test]
fn next_003_private_output() {
    let case = Case::new();
    let scope = case.publication("east", "licensed", "/");
    let selected = case.inputs(&scope, &["home"]);
    assert!(case.invoke("build", &[]).status.success());
    let target = case.report();
    let staging = target.with_extension("tmp");
    fs::write(&staging, "private").unwrap();
    case.refused("E_REPORT");
    assert!(fs::read(&staging).unwrap() == b"private");
    fs::remove_file(&staging).unwrap();
    let prior = case.accepted(&selected);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(target.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    let retained = case.operator.join("held");
    fs::rename(&target, &retained).unwrap();

    #[cfg(unix)]
    std::os::unix::fs::symlink(&retained, &target).unwrap();
    #[cfg(windows)]
    if let Err(error) = std::os::windows::fs::symlink_file(&retained, &target) {
        // Windows can require the Create symbolic links user right.
        assert_eq!(error.raw_os_error(), Some(1314));
        return;
    }
    case.refused("E_REPORT");
    assert!(target.is_symlink() && fs::read(&retained).unwrap() == prior);
}

#[test]
fn next_003_failed_summary() {
    let case = Case::new();
    let pin = case.commit();
    let scope = case.build(&pin);
    case.write("review.json", &json!({"scope":scope,"records":[]}));
    let (reader, sink) = std::io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_blodbok"))
        .arg("freshness")
        .arg(&case.project)
        .arg("--policy")
        .arg(&case.operator)
        .stdout(sink)
        .output()
        .unwrap();
    reason(&output, 2, "E_REPORT");
    assert!(!case.report().exists());
}
