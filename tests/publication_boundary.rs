//! NEXT-boundary@2. Feed only operator inputs to blodbok. Keep fixture oracles
//! and all assertions here, with no content or identifiers in failure output.
use blodbok_docs::PublicationScope;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Case {
    root: PathBuf,
    fixture: Value,
    request: Value,
    policy: Value,
}

fn source(record: &Value) -> String {
    let route = record["route"].as_str().unwrap().trim_matches('/');
    if route.is_empty() {
        "index.md".into()
    } else {
        format!("{route}.md")
    }
}

impl Case {
    fn new(collection: &str, audience: &str, mount: &str) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "blodbok-next-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("project/docs")).unwrap();
        fs::create_dir(root.join("operator")).unwrap();
        fs::write(root.join("project/blodbok.toml"), "").unwrap();
        let fixture: Value =
            serde_json::from_str(include_str!("../plans/verification/publication.json")).unwrap();
        let scope = json!({
            "collection": collection, "audience": audience, "mount": mount,
            "policy": fixture["policyRevision"], "source": fixture["sourceRevision"]
        });
        let mut policy = fixture["operatorPolicy"]["P1"].clone();
        policy["scope"] = scope.clone();
        policy["enabled"] = json!([
            "embeddedSource",
            "navigation",
            "pager",
            "search",
            "sitemap",
            "feed",
            "alias",
            "edit",
            "summary",
            "agent",
            "query"
        ]);
        policy["url"] = json!("https://docs.example.org");
        policy["editUrl"] = json!("https://github.com/example/project/edit/main/docs/");
        policy["aliases"] = json!({});
        let mut records = Vec::new();
        for (id, record) in fixture["records"].as_object().unwrap() {
            let path = source(record);
            policy["aliases"][id] = json!(format!("/old-{id}/"));
            records.push(json!({"id": id, "path": path, "policy": scope["policy"]}));
            if record["present"] == false {
                continue;
            }
            let marker = format!("MARK_{collection}_{audience}_{id}_END");
            let flag = record["visibility"]
                .as_str()
                .map_or(String::new(), |v| format!("{v}: true\n"));
            let claim = if record["claimsPermission"] == true {
                "permission: true\n"
            } else {
                ""
            };
            let mut text = record["text"].as_str().unwrap_or("").to_string();
            if let Some(headings) = record["headings"].as_array() {
                for heading in headings {
                    text.push_str(&format!("\n\n## {}", heading.as_str().unwrap()));
                }
                text.push_str("\n\n[Jump](#same-1)");
            }
            if id == "link" {
                text.push_str(&marker);
            }
            fs::write(
                root.join("project/docs").join(path),
                format!("---\ntitle: {marker}\ndate: 2026-12-27\ndescription: About{marker}\n{flag}{claim}---\n{text}\n"),
            )
            .unwrap();
        }
        let request = json!({"scope": scope, "records": records});
        Self {
            root,
            fixture,
            request,
            policy,
        }
    }

    fn build(&self) -> Output {
        for (file, data) in [
            ("request.json", &self.request),
            ("policy.json", &self.policy),
        ] {
            fs::write(self.root.join("operator").join(file), data.to_string()).unwrap();
        }
        self.invoke()
    }

    fn invoke(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_blodbok"))
            .current_dir(&self.root)
            .args(["build", "project", "--policy", "operator"])
            .output()
            .unwrap()
    }

    fn output(&self, name: &str) -> String {
        fs::read_to_string(self.root.join("operator/dist/site").join(name)).unwrap()
    }

    fn marker(&self, id: &str) -> String {
        let scope = &self.request["scope"];
        format!(
            "MARK_{}_{}_{id}_END",
            scope["collection"].as_str().unwrap(),
            scope["audience"].as_str().unwrap()
        )
    }

    fn manifest(&self) -> Value {
        serde_json::from_slice(&fs::read(self.root.join("operator/dist/manifest.json")).unwrap())
            .unwrap()
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn next_001_1_manifest() {
    let case = Case::new("east", "public", "/");
    let result = case.build();
    assert!(result.status.success(), "NEXT-001@1 missing governed build");
    let manifest = case.manifest();
    assert!(manifest["scope"] == case.request["scope"]);
    let records = manifest["records"].as_object().unwrap();
    assert_eq!(
        records.len(),
        case.fixture["records"].as_object().unwrap().len()
    );
    for (id, record) in case.fixture["records"].as_object().unwrap() {
        let decision = &records[id];
        assert!(decision["route"] == record["route"]);
        assert!(decision["reason"] == case.fixture["expectedReasons"][id]);
        let reader = case.fixture["sets"]["reader"]["allow"]
            .as_array()
            .unwrap()
            .contains(&json!(id));
        assert!(decision["html"] == reader);
        assert!(
            case.root
                .join("operator/dist/site")
                .join(record["route"].as_str().unwrap().trim_start_matches('/'))
                .join("index.html")
                .exists()
                == reader
        );
    }
}

fn matrix(mut check: impl FnMut(Case)) {
    let f: Value =
        serde_json::from_str(include_str!("../plans/verification/publication.json")).unwrap();
    let values = |key: &str| {
        f[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
    };
    for collection in values("collections") {
        for audience in values("audiences") {
            for mount in values("mounts") {
                check(Case::new(collection, audience, mount));
            }
        }
    }
}

#[test]
fn next_export_1_surfaces() {
    matrix(|case| {
        let result = case.build();
        assert!(result.status.success(), "NEXT-EXPORT@1");
        assert!(result.stderr.is_empty() && result.stdout == b"Built 4 pages\n");
        case.verify_surfaces(&case.fixture["changes"][0], &case.manifest());
    });
}

fn nav_targets<'a>(doc: &'a str, start: &str) -> Vec<&'a str> {
    let nav = doc
        .split_once(start)
        .unwrap()
        .1
        .split_once("</nav>")
        .unwrap()
        .0;
    nav.split("href=\"")
        .skip(1)
        .map(|s| s.split_once('"').unwrap().0)
        .collect()
}

impl Case {
    fn allowed(&self, step: &Value, id: &str, set: &str) -> bool {
        let contains = |list: &Value| {
            list.as_array()
                .is_some_and(|ids| ids.iter().any(|item| item == id))
        };
        contains(&self.fixture["sets"][set]["allow"]) && !contains(&step["denyEverywhere"])
    }

    // Recompute the oracle from the fixture at every transition. A scan for
    // forbidden markers alone cannot detect missing or duplicate records.
    fn verify_surfaces(&self, step: &Value, manifest: &Value) {
        let scope = &self.request["scope"];
        let mount = scope["mount"].as_str().unwrap();
        assert!(manifest["scope"] == *scope);
        let records = self.fixture["records"].as_object().unwrap();
        assert_eq!(
            manifest["records"].as_object().unwrap().len(),
            records.len()
        );
        let site = self.root.join("operator/dist/site");
        let mut routes: Vec<_> = records
            .iter()
            .filter(|(id, _)| self.allowed(step, id, "visible"))
            .map(|(_, record)| {
                format!(
                    "{mount}{}",
                    record["route"].as_str().unwrap().trim_start_matches('/')
                )
            })
            .collect();
        // All records in this fixture belong to the same group with equal
        // rank. The root comes first, followed by the remaining route names.
        routes.sort();
        let targets: Vec<_> = routes.iter().map(String::as_str).collect();
        let search: Vec<Vec<String>> =
            serde_json::from_str(&self.output("assets/search.json")).unwrap();
        let home = self.allowed(step, "home", "visible");
        assert_eq!(search.len(), routes.len() + 2 * usize::from(home));
        for target in ["#same", "#same-1"] {
            assert_eq!(
                search
                    .iter()
                    .filter(|row| row[0] == target
                        && row[1] == self.marker("home")
                        && row[2] == "Same")
                    .count(),
                usize::from(home)
            );
        }
        let xml = |path: &str, entry: &str| {
            if routes.is_empty() {
                assert!(!site.join(path).exists());
                return String::new();
            }
            let body = self.output(path);
            assert_eq!(body.matches(entry).count(), routes.len());
            body
        };
        let sitemap = xml("sitemap.xml", "<loc>");
        let rss = xml("rss.xml", "<item>");
        let atom = xml("atom.xml", "<entry>");
        for (id, record) in records {
            let marker = self.marker(id);
            let decision = &manifest["records"][id];
            let path = record["route"].as_str().unwrap().trim_start_matches('/');
            let route = format!("{mount}{path}");
            assert!(decision["route"] == route);
            for (surface, set) in self.fixture["surfaces"].as_object().unwrap() {
                if surface != "assets" {
                    assert!(decision[surface] == self.allowed(step, id, set.as_str().unwrap()));
                }
            }
            let listed = self.allowed(step, id, "visible");
            let reader = self.allowed(step, id, "reader");
            assert!(site.join(path).join("index.html").exists() == reader);
            if reader {
                let doc = self.output(&format!("{path}index.html"));
                assert_eq!(doc.matches(&format!("<title>{marker} ·")).count(), 1);
                assert!(doc.contains("noindex") != listed);
                assert_eq!(
                    doc.matches(&format!("edit/main/docs/{}", source(record)))
                        .count(),
                    usize::from(listed)
                );
                assert!(doc.contains("AboutMARK") == listed);
                if listed {
                    assert!(doc.contains(&format!("About{marker}")));
                }
                if id == "home" {
                    assert!(
                        doc.contains("id=\"same\"")
                            && doc.contains("id=\"same-1\"")
                            && doc.contains("href=\"#same-1\"")
                    );
                }
                assert_eq!(doc.matches("id=\"bb-source\"").count(), 1);
                let source_text = doc
                    .split_once("id=\"bb-source\"")
                    .unwrap()
                    .1
                    .split_once("<pre>")
                    .unwrap()
                    .1
                    .split_once("</pre>")
                    .unwrap()
                    .0;
                let input = fs::read_to_string(self.root.join("project/docs").join(source(record)))
                    .unwrap();
                let body = input.split_once("\n---\n").unwrap().1;
                assert!(
                    source_text
                        .replace("&quot;", "\"")
                        .replace("&gt;", ">")
                        .replace("&lt;", "<")
                        .replace("&#39;", "'")
                        .replace("&amp;", "&")
                        == body
                );
                assert!(nav_targets(&doc, "id=\"bb-nav\"") == targets);
                let previous = targets.iter().copied().rev().find(|s| *s < route.as_str());
                let next = targets.iter().copied().find(|s| *s > route.as_str());
                let pager: Vec<_> = previous.into_iter().chain(next).collect();
                assert!(nav_targets(&doc, "class=\"pager\"") == pager);
            }
            let count = usize::from(listed);
            let url = format!("https://docs.example.org{route}");
            assert_eq!(sitemap.matches(&format!("<loc>{url}</loc>")).count(), count);
            assert_eq!(
                rss.matches(&format!("<item><title>{marker}</title><link>{url}</link>"))
                    .count(),
                count
            );
            assert_eq!(
                atom.matches(&format!(
                    "<entry><title>{marker}</title><id>{url}</id><link href=\"{url}\"/>"
                ))
                .count(),
                count
            );
            assert_eq!(
                search
                    .iter()
                    .filter(|row| row[0] == path && row[1] == marker)
                    .count(),
                count
            );
            let alias = format!("old-{id}/index.html");
            assert!(site.join(&alias).exists() == listed);
            if listed {
                assert_eq!(
                    self.output(&alias)
                        .matches(&format!("url={route}\""))
                        .count(),
                    1
                );
            }
        }
    }
}

#[test]
fn next_export_1_independent_switches() {
    let mut case = Case::new("east", "signed-in", "/manual/");
    let surfaces = case.policy["enabled"].as_array().unwrap().clone();
    for selection in &surfaces {
        case.policy["enabled"] = json!([selection]);
        assert!(case.build().status.success());
        let manifest = case.manifest();
        let doc = case.output("index.html");
        for action in [
            "id=\"bb-copy-page\"",
            "class=\"source-view\"",
            "id=\"bb-source\"",
        ] {
            assert!(doc.contains(action) == (selection == "embeddedSource"));
        }
        assert!(doc.contains("class=\"find\"") == (selection == "search"));
        for surface in &surfaces {
            let enabled = surface == selection;
            let key = surface.as_str().unwrap();
            assert!(manifest["records"]["home"][key] == enabled);
            let present = match key {
                "agent" | "query" => continue, // Projection only.
                "embeddedSource" => doc.contains("<pre>Start Å"),
                "navigation" => doc
                    .split_once("id=\"bb-nav\"")
                    .unwrap()
                    .1
                    .split_once("</nav>")
                    .unwrap()
                    .0
                    .contains("href=\"/manual/one/"),
                "pager" => doc.contains("rel=\"next\""),
                "search" => case.output("assets/search.json") != "[]",
                "sitemap" => case.root.join("operator/dist/site/sitemap.xml").exists(),
                "feed" => case.root.join("operator/dist/site/rss.xml").exists(),
                "alias" => case
                    .root
                    .join("operator/dist/site/old-home/index.html")
                    .exists(),
                "edit" => doc.contains("edit/main/docs/"),
                "summary" => doc.contains("AboutMARK"),
                _ => unreachable!(),
            };
            assert!(enabled == present);
        }
    }
}

impl Case {
    fn append(&self, id: &str, text: &str) {
        use std::io::Write;
        let path = self
            .root
            .join("project/docs")
            .join(source(&self.fixture["records"][id]));
        fs::OpenOptions::new()
            .append(true)
            .open(path)
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }

    fn add_assets(&mut self) {
        for (owner, assets) in self.fixture["assets"].as_object().unwrap() {
            for asset in assets.as_array().unwrap() {
                let relative = asset.as_str().unwrap();
                let id = relative.trim_start_matches("./");
                let marker = self.marker(id);
                let body = match id {
                    "diagram.svg" => {
                        self.append(
                            owner,
                            &format!(
                                "\n```mermaid\nflowchart TD\nA[\"{marker}\"] --> B[End]\n```\n"
                            ),
                        );
                        self.policy["diagrams"] = json!({owner:[id]});
                        continue;
                    }
                    "theme.css" => {
                        self.policy["styles"] = json!({owner:[id]});
                        let font = self.fixture["assets"][id][0].as_str().unwrap();
                        format!(
                            ":root{{--id:{marker}}}@font-face{{font-family:F;src:url(\"{font}\")}}"
                        )
                        .into_bytes()
                    }
                    "fonts/regular.woff2" => [b"wOF2\x80".as_slice(), marker.as_bytes()].concat(),
                    _ => {
                        if owner != "unreferenced" {
                            self.append(owner, &format!("\n![Figure]({relative})\n"));
                        }
                        format!("<svg><title>{marker}</title></svg>").into_bytes()
                    }
                };
                let path = self.root.join("project/docs").join(id);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, body).unwrap();
            }
        }
    }
}

#[test]
fn next_assets_1_reachability() {
    matrix(|mut case| {
        case.add_assets();
        let result = case.build();
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "NEXT-ASSETS@1"
        );
        let manifest = case.manifest();
        let assets = manifest["assets"].as_object().unwrap();
        let reachable = &case.fixture["sets"]["reachable"];
        assert_eq!(
            assets.len(),
            reachable["allow"].as_array().unwrap().len()
                + reachable["deny"].as_array().unwrap().len()
        );
        let mount = manifest["scope"]["mount"].as_str().unwrap();
        for (id, asset) in assets {
            let allowed = reachable["allow"].as_array().unwrap().contains(&json!(id));
            assert!(asset["assets"] == allowed);
            if allowed {
                assert!(asset["reason"] == "approved");
                let route = asset["route"]
                    .as_str()
                    .unwrap()
                    .strip_prefix(mount)
                    .unwrap();
                let bytes = fs::read(case.root.join("operator/dist/site").join(route)).unwrap();
                assert!(String::from_utf8_lossy(&bytes).contains(&case.marker(id)));
                if id == "diagram.svg" {
                    assert!(bytes.starts_with(b"<svg"));
                }
            } else {
                assert!(asset["reason"] == case.fixture["expectedReasons"][id]);
                assert!(
                    !case
                        .root
                        .join("operator/dist/site/assets/media")
                        .join(id)
                        .exists()
                );
            }
        }
        let doc = case.output("index.html");
        for url in ["media/illustration.svg", "diagram-0.svg", "media/theme.css"] {
            assert!(doc.contains(&format!("{mount}assets/{url}")));
        }
    });
}

type Tree = BTreeMap<String, Vec<u8>>;

fn tree(root: &Path) -> Tree {
    fn visit(root: &Path, path: &Path, out: &mut Tree) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, out);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                out.insert(name, fs::read(path).unwrap());
            }
        }
    }
    let mut out = Tree::new();
    visit(root, root, &mut out);
    out
}

impl Case {
    fn bundle(&self) -> Tree {
        tree(&self.root.join("operator/dist"))
    }

    fn rejected(&self, result: Output, before: &Tree, code: &str, number: usize) {
        assert!(!result.status.success(), "NEXT-REJECT@1 case {number}");
        assert!(
            result.stdout.is_empty() && result.stderr == format!("blodbok: {code}\n").as_bytes(),
            "NEXT-REJECT@1 code {number}"
        );
        assert!(self.bundle() == *before);
        for dir in [".blodbok-previous", ".blodbok-building"] {
            assert!(!self.root.join("operator").join(dir).exists());
        }
        assert!(!self.root.join("project/dist").exists());
    }
}

#[test]
fn next_reject_1_controls() {
    let controls = [
        "unknown audience",
        "missing policy",
        "unknown policy",
        "mixed policy",
        "duplicate canonical destination",
        "unclassified transitive font",
        "denied transitive font",
        "cross-policy link",
        "private comment in export",
        "internal metadata in export",
        "stale manifest",
    ];
    for (number, change) in controls.into_iter().enumerate() {
        let mut case = Case::new("east", "public", "/");
        case.add_assets();
        assert!(case.build().status.success());
        let before = case.bundle();
        let request = &mut case.request;
        match change {
            "unknown audience" => request["scope"]["audience"] = json!("unknown"),
            "missing policy" => fs::remove_file(case.root.join("operator/policy.json")).unwrap(),
            "unknown policy" => request["scope"]["policy"] = json!("unknown"),
            "mixed policy" => request["records"][0]["policy"] = json!("P2"),
            "duplicate canonical destination" => {
                request["records"][0]["path"] = request["records"][1]["path"].clone()
            }
            "unclassified transitive font" => case.policy["approvedAssets"]
                .as_array_mut()
                .unwrap()
                .retain(|id| id != "fonts/regular.woff2"),
            "denied transitive font" => {
                case.policy["deniedAssets"] = json!(["fonts/regular.woff2"])
            }
            "cross-policy link" | "internal metadata in export" => {
                let file = case.root.join("project/docs/index.md");
                let text = fs::read_to_string(&file).unwrap();
                fs::write(
                    file,
                    if change == "cross-policy link" {
                        text.replace("[Jump](#same-1)", "[Jump](/held/)")
                    } else {
                        text.replace("title: ", "internal: SENSITIVE\ntitle: ")
                    },
                )
                .unwrap();
            }
            "private comment in export" => case.append("home", "\n<!-- SENSITIVE -->\n"),
            "stale manifest" => request["scope"]["source"] = json!("S0"),
            _ => unreachable!(),
        }
        let result = if change == "missing policy" {
            case.invoke()
        } else {
            case.build()
        };
        case.rejected(
            result,
            &before,
            case.fixture["invalid"][change].as_str().unwrap(),
            number + 1,
        );
    }
}

#[test]
fn next_reject_1_unclassified_links() {
    let case = Case::new("east", "licensed", "/manual/");
    case.append("home", "\n[Approved](one.md)\n");
    assert!(case.build().status.success());
    let before = case.bundle();
    let file = case.root.join("project/docs/index.md");
    let text = fs::read_to_string(&file).unwrap();
    for (n, destination) in [
        "/direct/",
        "direct.md",
        "/held/",
        "https://docs.example.org/manual/held/",
        "//other.example.org/",
        "http://other.example.org/path",
        "mailto:user@example.org",
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(&file, text.replace("one.md", destination)).unwrap();
        case.rejected(case.build(), &before, "E_LINK", n + 20);
    }
}

#[test]
fn next_export_1_direct_root() {
    let case = Case::new("west", "signed-in", "/manual/");
    assert!(case.build().status.success());
    assert!(case.output("one/index.html").contains("href=\"/manual/\""));
    let file = case.root.join("project/docs/index.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(file, text.replacen("title: ", "unlisted: true\ntitle: ", 1)).unwrap();
    assert!(case.build().status.success());
    assert!(case.output("index.html").contains("noindex"));
    for file in [
        "one/index.html",
        "404.html",
        "assets/search.json",
        "atom.xml",
        "sitemap.xml",
    ] {
        let doc = case.output(file);
        assert!(!doc.contains("href=\"/manual/\"") && !doc.contains(&case.marker("home")));
    }
}

#[test]
fn next_export_1_redistribution() {
    for (number, change) in [
        "offline export without approval",
        "offline gated audience",
        "offline gated audience",
        "offline direct-only record",
    ]
    .into_iter()
    .enumerate()
    {
        let mut case = Case::new("east", "public", "/");
        case.add_assets();
        for id in ["draft", "link", "denied", "removed"] {
            let path = case
                .root
                .join("project/docs")
                .join(source(&case.fixture["records"][id]));
            if path.exists() {
                fs::remove_file(path).unwrap();
            }
            case.request["records"]
                .as_array_mut()
                .unwrap()
                .retain(|r| r["id"] != id);
            case.policy["eligible"]
                .as_array_mut()
                .unwrap()
                .retain(|name| name != id);
            case.policy["denied"]
                .as_array_mut()
                .unwrap()
                .retain(|name| name != id);
            case.policy["aliases"].as_object_mut().unwrap().remove(id);
        }
        case.request["offline"] = json!(true);
        case.policy["offline"] = json!(true);
        assert!(
            case.build().status.success(),
            "NEXT-EXPORT@1 offline approval"
        );
        let manifest = case.manifest();
        for field in ["records", "assets"] {
            let set = case.fixture["offlineApprovedPublicOnly"][field]
                .as_str()
                .unwrap();
            let expected = case.fixture["sets"][set]["allow"].as_array().unwrap();
            let actual = manifest["offline"][field].as_array().unwrap();
            assert!(
                actual.len() == expected.len() && expected.iter().all(|id| actual.contains(id))
            );
        }
        let before = case.bundle();
        assert!(!before.keys().any(|file| file.contains("offline")));
        match change {
            "offline export without approval" => case.policy["offline"] = json!(false),
            "offline gated audience" => {
                let audience = if number == 1 { "signed-in" } else { "licensed" };
                case.request["scope"]["audience"] = json!(audience);
                case.policy["scope"]["audience"] = json!(audience);
            }
            "offline direct-only record" => {
                let file = case.root.join("project/docs/two.md");
                let text = fs::read_to_string(&file).unwrap();
                fs::write(file, text.replacen("title: ", "unlisted: true\ntitle: ", 1)).unwrap();
            }
            _ => unreachable!(),
        }
        case.rejected(
            case.build(),
            &before,
            case.fixture["invalid"][change].as_str().unwrap(),
            number + 13,
        );
    }
}

fn scope(value: &Value) -> PublicationScope {
    serde_json::from_value(value.clone()).unwrap()
}

#[test]
fn next_replace_1_scope_comparisons() {
    let case = Case::new("east", "public", "/");
    assert!(case.build().status.success());
    let original = case.manifest();
    let key = scope(&original["scope"]);
    assert!(key.verify(&scope(&case.policy["scope"])).is_ok());
    for (field, other) in [
        ("collection", "west"),
        ("audience", "licensed"),
        ("mount", "/manual/"),
        ("policy", "P2"),
        ("source", "S2"),
    ] {
        let mut current = case.policy["scope"].clone();
        current[field] = json!(other);
        assert!(key.verify(&scope(&current)) == Err("E_REVISION"));
    }
}

// Fixed synthetic credentials and clock. No network, provider, real session
// or host implementation is involved.
#[derive(Clone, Copy)]
struct Access {
    signed_in: bool,
    entitled: bool,
    revoked: bool,
    expires: u64,
}
const NOW: u64 = 1_798_329_600;
const GRANT: Access = Access {
    signed_in: true,
    entitled: true,
    revoked: false,
    expires: NOW + 30,
};
const ANON: Access = Access {
    signed_in: false,
    entitled: false,
    ..GRANT
};

#[derive(Default)]
struct Host {
    cache: BTreeMap<(PublicationScope, String), (PublicationScope, Vec<u8>)>,
}

impl Host {
    fn read(&mut self, case: &Case, path: &str, access: Access) -> Result<Vec<u8>, &'static str> {
        let current = scope(&case.policy["scope"]);
        if current.audience != "public"
            && (!access.signed_in
                || access.revoked
                || access.expires <= NOW
                || current.audience == "licensed" && !access.entitled)
        {
            return Err("E_DENIED");
        }
        let manifest = scope(&case.manifest()["scope"]);
        manifest.verify(&current)?;
        let key = (current.clone(), path.to_owned());
        if let Some((stored, bytes)) = self.cache.get(&key) {
            stored.verify(&current)?;
            return Ok(bytes.clone());
        }
        let bytes =
            fs::read(case.root.join("operator/dist/site").join(path)).map_err(|_| "E_DENIED")?;
        self.cache.insert(key, (manifest, bytes.clone()));
        Ok(bytes)
    }

    fn invalidate(&mut self, current: &PublicationScope) {
        self.cache.retain(|(scope, _), _| {
            scope.collection != current.collection
                || scope.audience != current.audience
                || scope.mount != current.mount
                || scope == current
        });
    }
}

impl Case {
    fn apply(&mut self, step: &Value) {
        let revision = step["policy"].as_str().unwrap();
        let policy = &self.fixture["operatorPolicy"][revision];
        if step["source"] != self.request["scope"]["source"] {
            fs::remove_file(self.root.join("project/docs/two.md")).unwrap();
        }
        if let Some(revoke) = policy["revoke"].as_array() {
            assert!(policy["parent"] == self.policy["scope"]["policy"]);
            self.policy["eligible"]
                .as_array_mut()
                .unwrap()
                .retain(|id| !revoke.contains(id));
            self.policy["denied"]
                .as_array_mut()
                .unwrap()
                .extend_from_slice(revoke);
        }
        self.request["scope"]["source"] = step["source"].clone();
        self.request["scope"]["policy"] = step["policy"].clone();
        self.policy["scope"] = self.request["scope"].clone();
        for record in self.request["records"].as_array_mut().unwrap() {
            record["policy"] = step["policy"].clone();
        }
    }

    fn verify_output(&self, step: &Value, host: &mut Host) {
        let manifest = self.manifest();
        let current = scope(&self.policy["scope"]);
        assert!(scope(&manifest["scope"]) == current);
        let excluded = |id: &str| {
            step["denyEverywhere"]
                .as_array()
                .is_some_and(|deny| deny.contains(&json!(id)))
        };
        self.verify_surfaces(step, &manifest);
        let allowed = |id: &str, set: &str| self.allowed(step, id, set);
        let mut expected: BTreeSet<_> = [
            "404.html",
            "assets/blodbok.css",
            "assets/static.css",
            "assets/mode.js",
            "assets/blodbok.js",
            "assets/inter.woff2",
            "assets/Inter-OFL.txt",
            "assets/mark.svg",
            "assets/search.json",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let mut markers = BTreeSet::new();
        for (id, record) in self.fixture["records"].as_object().unwrap() {
            let decision = &manifest["records"][id];
            let reason = match (id.as_str(), excluded(id)) {
                ("second", true) => "absent",
                (_, true) => "policy-denied",
                _ => self.fixture["expectedReasons"][id].as_str().unwrap(),
            };
            assert!(decision["reason"] == reason);
            let route = record["route"].as_str().unwrap().trim_start_matches('/');
            if allowed(id, "reader") {
                expected.insert(format!("{route}index.html"));
                markers.insert(self.marker(id));
            }
            if allowed(id, "visible") {
                expected.insert(format!("old-{id}/index.html"));
                expected.extend(["sitemap.xml", "rss.xml", "atom.xml"].map(String::from));
            }
        }
        for set in ["allow", "deny"] {
            for value in self.fixture["sets"]["reachable"][set].as_array().unwrap() {
                let id = value.as_str().unwrap();
                let asset = &manifest["assets"][id];
                assert!(
                    asset["assets"] == allowed(id, "reachable"),
                    "NEXT-REPLACE@1 asset decision"
                );
                if allowed(id, "reachable") {
                    markers.insert(self.marker(id));
                    let path = if id == "diagram.svg" {
                        "assets/diagram-0.svg".to_string()
                    } else {
                        format!("assets/media/{id}")
                    };
                    assert!(asset["reason"] == "approved");
                    assert!(asset["route"] == format!("{}{path}", current.mount));
                    let bytes = fs::read(self.root.join("operator/dist/site").join(&path)).unwrap();
                    assert!(String::from_utf8_lossy(&bytes).contains(&self.marker(id)));
                    expected.insert(path);
                } else if excluded(id) {
                    assert!(asset["reason"] == "unreachable");
                }
            }
        }
        let files = tree(&self.root.join("operator/dist/site"));
        assert!(files.keys().eq(expected.iter()));
        for (name, bytes) in &files {
            check_markers(name, bytes, &markers);
            let first = host.read(self, name, GRANT).unwrap();
            assert!(first == *bytes && host.read(self, name, GRANT).unwrap() == *bytes);
        }
        for ((key, name), (cached, bytes)) in &host.cache {
            if key.collection == current.collection
                && key.audience == current.audience
                && key.mount == current.mount
            {
                assert!(key == &current, "NEXT-REPLACE@1 stale cache key");
                assert!(cached == key && files.get(name) == Some(bytes));
                check_markers(name, bytes, &markers);
            }
        }
    }
}

fn check_markers(path: &str, bytes: &[u8], allowed: &BTreeSet<String>) {
    let text = if path.ends_with(".json") {
        let rows: Vec<Vec<String>> = serde_json::from_slice(bytes).unwrap();
        rows.into_iter().flatten().collect::<Vec<_>>().join(" ")
    } else {
        String::from_utf8_lossy(bytes)
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
    };
    for input in [path, &text] {
        for (n, _) in input.match_indices("MARK_") {
            let token = &input[n..];
            assert!(allowed.iter().any(|marker| token.starts_with(marker)));
            if path != "direct/index.html" {
                assert!(!token.split_once("_END").unwrap().0.ends_with("_link"));
            }
        }
    }
}

#[test]
fn next_replace_1_simulation() {
    let mut cases = Vec::new();
    matrix(|mut case| {
        case.add_assets();
        cases.push(case);
    });
    let mut host = Host::default();
    let changes = cases[0].fixture["changes"].as_array().unwrap().clone();
    for (n, step) in changes.iter().enumerate() {
        for case in &mut cases {
            let before = (n != 0).then(|| case.bundle());
            case.apply(step);
            let current = scope(&case.policy["scope"]);
            if let Some(code) = step["error"].as_str() {
                // Block the real replacement at the exclusive staging slot.
                let staging = case.root.join("operator/.blodbok-building");
                fs::create_dir(&staging).unwrap();
                let failed = case.build();
                fs::remove_dir(staging).unwrap();
                case.rejected(failed, before.as_ref().unwrap(), code, 17);
                assert!(case.output("index.html").contains(&case.marker("home")));
                let stale = case.fixture["invalid"]["stale manifest"].as_str().unwrap();
                for path in tree(&case.root.join("operator/dist/site")).keys() {
                    assert!(host.read(case, path, GRANT) == Err(stale));
                    assert!(Host::default().read(case, path, GRANT) == Err(stale));
                }
            }
            // Other partitions must stay warm. Checking only the newly
            // populated keys would let a global cache clear go unnoticed.
            let warmed = host.cache.clone();
            host.invalidate(&current);
            for (key, value) in &warmed {
                let (old, _) = key;
                if old.collection != current.collection
                    || old.audience != current.audience
                    || old.mount != current.mount
                    || old == &current
                {
                    assert!(
                        host.cache.get(key) == Some(value),
                        "NEXT-REPLACE@1 lost warm entry"
                    );
                }
            }
            let result = case.build();
            assert!(result.status.success() && result.stderr.is_empty());
            if n == 1 {
                assert!(before.unwrap() == case.bundle());
            }
            case.verify_output(step, &mut host);
        }
        // Alternate collections through the same store; only one component
        // of the lookup key changes at a time.
        for pair in cases[..6].iter().zip(&cases[6..]) {
            for case in [pair.0, pair.1, pair.0, pair.1] {
                let path = "direct/index.html";
                let bytes = host.read(case, path, GRANT).unwrap();
                assert!(
                    String::from_utf8(bytes)
                        .unwrap()
                        .contains(&case.marker("link"))
                );
                let audience = &case.policy["scope"]["audience"];
                if audience != "public" {
                    assert!(host.read(case, path, ANON) == Err("E_DENIED"));
                    let signed = Access {
                        entitled: false,
                        ..GRANT
                    };
                    if audience == "licensed" {
                        assert!(host.read(case, path, signed) == Err("E_DENIED"));
                    } else {
                        assert!(host.read(case, path, signed).is_ok());
                    }
                    assert!(
                        host.read(
                            case,
                            path,
                            Access {
                                revoked: true,
                                ..GRANT
                            }
                        ) == Err("E_DENIED")
                    );
                    assert!(
                        host.read(
                            case,
                            path,
                            Access {
                                expires: NOW,
                                ..GRANT
                            }
                        ) == Err("E_DENIED")
                    );
                }
            }
        }
    }
}

#[test]
fn next_reject_1_stale_cache() {
    let case = Case::new("west", "licensed", "/manual/");
    assert!(case.build().status.success());
    let mut host = Host::default();
    let path = "index.html";
    let key = (scope(&case.policy["scope"]), path.to_string());
    assert!(host.read(&case, path, GRANT).is_ok());
    assert!(host.read(&case, path, GRANT).is_ok());
    host.cache.get_mut(&key).unwrap().0.source = "S0".into();
    assert!(
        host.read(&case, path, GRANT)
            == Err(case.fixture["invalid"]["stale cache"].as_str().unwrap())
    );
}

#[test]
fn next_assets_1_nested_styles() {
    let mut case = Case::new("east", "public", "/");
    case.add_assets();
    case.policy["approvedAssets"]
        .as_array_mut()
        .unwrap()
        .push(json!("styles/font.css"));
    let docs = case.root.join("project/docs");
    fs::create_dir(docs.join("styles")).unwrap();
    fs::write(
        docs.join("styles/font.css"),
        "@font-face{font-family:F;src:url('../fonts/regular.woff2')}",
    )
    .unwrap();
    for import in [
        "@import 'styles/font.css';",
        "@import url(styles/font.css);",
    ] {
        fs::write(docs.join("theme.css"), import).unwrap();
        assert!(case.build().status.success());
        assert!(
            case.output("assets/media/styles/font.css")
                .contains("../fonts/regular.woff2")
        );
        let before = case.bundle();
        case.policy["deniedAssets"] = json!(["fonts/regular.woff2"]);
        case.rejected(case.build(), &before, "E_ASSET", 31);
        case.policy["deniedAssets"] = json!([]);
    }
    let before = case.bundle();
    for css in [
        "@import 'https://other.example.org/x.css';",
        "p{background:url(../../missing.svg)}",
        "p{background:image-set('held.svg' 1x)}",
    ] {
        fs::write(docs.join("theme.css"), css).unwrap();
        case.rejected(case.build(), &before, "E_ASSET", 32);
    }
}

#[test]
fn next_reject_1_asset_diagnostics() {
    let mut case = Case::new("east", "licensed", "/");
    case.add_assets();
    assert!(case.build().status.success());
    let before = case.bundle();
    let docs = case.root.join("project/docs");
    let old = fs::read_to_string(docs.join("index.md")).unwrap();
    fs::write(
        docs.join("index.md"),
        old.replace("flowchart TD", "SENSITIVE"),
    )
    .unwrap();
    case.rejected(case.build(), &before, "E_ASSET", 33);
    fs::write(docs.join("index.md"), old).unwrap();
    fs::write(
        docs.join("illustration.svg"),
        r#"<svg><image href="held.svg"/></svg>"#,
    )
    .unwrap();
    case.rejected(case.build(), &before, "E_ASSET", 34);
}

#[test]
fn next_reject_1_alias_targets() {
    let mut case = Case::new("west", "signed-in", "/");
    assert!(case.build().status.success());
    let before = case.bundle();
    for alias in ["", "/one/", "/OnE", "/two/", "/gone/", "/old-home/"] {
        case.policy["aliases"]["first"] = json!(alias);
        case.rejected(case.build(), &before, "E_ROUTE", 35);
    }
}

#[test]
fn next_001_1_external_authority() {
    let case = Case::new("east", "signed-in", "/manual/");
    assert!(case.build().status.success());
    let before = case.bundle();
    fs::write(
        case.root.join("project/blodbok.toml"),
        "url='https://other.example.org/'\n[redirects]\n'/historical/'='held.md'",
    )
    .unwrap();
    assert!(case.build().status.success() && case.bundle() == before);
    let linked = case.root.join("project/docs/policy.json");
    fs::rename(case.root.join("operator/policy.json"), &linked).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(linked, case.root.join("operator/policy.json")).unwrap();
    case.rejected(case.invoke(), &before, "E_POLICY", 36);
}

// NEXT-001-F1, NEXT-REJECT@1 case 09. The raw scalar can carry private
// comments even though its field is approved and the body is clean.
#[test]
fn next_reject_1_frontmatter_comments() {
    for (n, (field, value, suffix)) in [
        ("title", "Guide", " # private"),
        ("description", "Text", " # private"),
        ("group", "Text", " # private"),
        ("sidebar_label", "Text", " # private"),
        ("title", "C# Guide", " # private"),
        ("title", "\"Guide # Topics\"", " # private"),
        ("title", "'Guide # Topics'", " # private"),
        ("title", r#""A \"quote\" # topic""#, "\t#private"),
        ("title", "'Reader''s # guide'", " #private"),
        ("description", "", " # private"),
        ("description", "\n  'Guide # Topics'", " # private"),
        ("description", r#""Path \\""#, " # private"),
        ("unlisted", "false", " # private"),
        ("description", "Text\n  more", " #private"),
        ("description", ">\n  more", " #private"),
        ("description", "Text", "\n  # private"),
        ("description", "Text", "\n# private"),
        ("description", "Reader's guide", " # private"),
        ("description", "See page#section", "\t#"),
        ("description", "Markdown", " # \"quoted\""),
        ("title", "\"First\n  second # topic\"", " # private"),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut case, id) = if n < 4 {
            (Case::new("east", "public", "/"), "first")
        } else {
            (Case::new("west", "signed-in", "/manual/"), "second")
        };
        case.add_assets();
        let file = case
            .root
            .join("project/docs")
            .join(source(&case.fixture["records"][id]));
        let input = fs::read_to_string(&file).unwrap();
        let prefix = format!("{field}:");
        let mut rows: Vec<_> = input
            .lines()
            .filter(|row| !row.starts_with(&prefix))
            .collect();
        let clean = format!("{prefix} {value}");
        rows.insert(1, &clean);
        let baseline = rows.join("\n");
        fs::write(&file, &baseline).unwrap();
        let good = case.build();
        assert!(
            good.status.success() && good.stderr.is_empty(),
            "NEXT-001-F1 twin {n}"
        );
        let before = case.bundle();
        if field == "title" && !value.contains('\n') {
            let rows: Vec<Vec<String>> =
                serde_json::from_str(&case.output("assets/search.json")).unwrap();
            let literal = value.trim_matches(['\'', '"']);
            assert!(rows.iter().any(|row| row[1] == literal));
        }
        fs::write(
            &file,
            baseline.replacen(&clean, &format!("{clean}{suffix}"), 1),
        )
        .unwrap();
        case.rejected(case.build(), &before, "E_METADATA", 40 + n);
    }
}

// C-003, NEXT-REJECT@1. A diagram also reaches alt text, code and search
// independently of the embedded Markdown switch.
#[test]
fn next_producer_mermaid_comments() {
    let mut case = Case::new("east", "public", "/");
    case.policy["enabled"] = json!(["search"]);
    case.policy["diagrams"] = json!({"home":["diagram.svg"]});
    case.append(
        "home",
        "\n```text\n%% example\n```\n\n```mermaid\nflowchart TD\nA[\"100%% sure\"] --> B\n```\n",
    );
    let file = case.root.join("project/docs/index.md");
    let clean = fs::read_to_string(&file).unwrap();
    assert!(case.build().status.success());
    assert!(case.output("index.html").contains("%% example"));
    assert!(case.output("assets/search.json").contains("100%% sure"));
    fs::write(
        &file,
        clean.replace(
            "flowchart TD",
            "%%{init: {\"theme\":\"dark\"}}%%\nflowchart TD",
        ),
    )
    .unwrap();
    assert!(case.build().status.success());
    fs::write(&file, &clean).unwrap();
    assert!(case.build().status.success());
    let before = case.bundle();
    for (n, comment) in ["\n%% private", "\n   %% private", " %% private"]
        .iter()
        .enumerate()
    {
        fs::write(
            &file,
            clean.replace("flowchart TD", &format!("flowchart TD{comment}")),
        )
        .unwrap();
        case.rejected(case.build(), &before, "E_METADATA", 70 + n);
    }
    // The same ordinary Markdown project still accepts diagram comments.
    fs::write(
        &file,
        clean.replace("flowchart TD", "flowchart TD\n%% comment"),
    )
    .unwrap();
    let ordinary = Command::new(env!("CARGO_BIN_EXE_blodbok"))
        .current_dir(&case.root)
        .args(["build", "project"])
        .output()
        .unwrap();
    assert!(ordinary.status.success());
}

// C-004, NEXT-ASSETS@1. The leading H1 supplies text only. Its destinations
// must still validate, even when neither HTML nor source retains the link.
#[test]
fn next_producer_heading_reachability() {
    let mut case = Case::new("east", "public", "/manual/");
    case.policy["enabled"] = json!([]);
    case.policy["offline"] = json!(true);
    case.request["offline"] = json!(true);
    case.request["records"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r["id"] == "home");
    let docs = case.root.join("project/docs");
    fs::write(docs.join("illustration.svg"), "<svg/>").unwrap();
    let file = docs.join("index.md");
    for reference in ["![image](illustration.svg)", "[link](illustration.svg)"] {
        for (heading, body, reachable) in [
            ("", reference, true),
            (reference, reference, true),
            ("", "", false),
            (reference, "", false),
        ] {
            fs::write(&file, format!("# Welcome {heading}\n\n{body}\n")).unwrap();
            assert!(case.build().status.success());
            let manifest = case.manifest();
            assert!(
                case.output("index.html")
                    .contains("assets/media/illustration.svg")
                    == reachable
            );
            assert!(
                case.root
                    .join("operator/dist/site/assets/media/illustration.svg")
                    .exists()
                    == reachable
            );
            assert!(manifest["assets"]["illustration.svg"]["assets"] == reachable);
            let reason = if reachable { "approved" } else { "unreachable" };
            assert!(manifest["assets"]["illustration.svg"]["reason"] == reason);
            assert!(
                manifest["offline"]["assets"]
                    == if reachable {
                        json!(["illustration.svg"])
                    } else {
                        json!([])
                    }
            );
        }
    }
    let before = case.bundle();
    for bad in ["![image](missing.svg)", "[link](/held/)"] {
        fs::write(&file, format!("# Welcome {bad}\n")).unwrap();
        case.rejected(case.build(), &before, "E_LINK", 73);
    }
    fs::write(&file, "# Welcome ![image](illustration.svg)\n").unwrap();
    case.policy["deniedAssets"] = json!(["illustration.svg"]);
    case.rejected(case.build(), &before, "E_ASSET", 74);
    case.policy["deniedAssets"] = json!([]);
    case.policy["enabled"] = json!(["embeddedSource"]);
    assert!(case.build().status.success());
    assert!(case.manifest()["offline"]["assets"] == json!(["illustration.svg"]));
    case.policy["deniedAssets"] = json!(["illustration.svg"]);
    let before = case.bundle();
    case.rejected(case.build(), &before, "E_ASSET", 75);
}
