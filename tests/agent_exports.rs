//! NEXT-002@1. Only the synthetic operator inventory and documents reach the
//! generator. Keep expected bytes and all identifying assertions in the test.
#[path = "../src/publication/agent_guard.rs"]
mod agent_guard;

use blodbok_docs::PublicationScope;
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Case {
    root: PathBuf,
    request: Value,
    policy: Value,
}

fn fixture() -> Value {
    serde_json::from_str(include_str!("../plans/verification/publication.json")).unwrap()
}

impl Case {
    fn new(collection: &str, audience: &str, mount: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "blodbok-agents-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let docs = root.join("project/docs");
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(&docs).unwrap();
        fs::create_dir(root.join("operator")).unwrap();
        fs::write(root.join("project/blodbok.toml"), "").unwrap();

        let f = fixture();
        let scope = json!({
            "collection": collection, "audience": audience, "mount": mount,
            "source": f["sourceRevision"], "policy": f["policyRevision"],
        });
        let mut policy = f["operatorPolicy"]["P1"].clone();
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
        policy["styles"] = json!({"home":["theme.css"]});
        policy["diagrams"] = json!({"home":["diagram.svg"]});
        let marker = |id: &str| format!("MARK_{collection}_{audience}_{id}_END");
        for assets in f["assets"].as_object().unwrap().values() {
            for name in assets.as_array().unwrap() {
                let name = name.as_str().unwrap().trim_start_matches("./");
                let label = marker(name);
                let data = match name {
                    "diagram.svg" => continue,
                    "theme.css" => format!(
                        ":root{{--id:{label}}}@font-face{{font-family:F;src:url(\"{}\")}}",
                        f["assets"][name][0].as_str().unwrap()
                    )
                    .into_bytes(),
                    "fonts/regular.woff2" => [b"wOF2\x80".as_slice(), label.as_bytes()].concat(),
                    _ => format!("<svg><title>{label}</title></svg>").into_bytes(),
                };
                let path = docs.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, data).unwrap();
            }
        }
        let mut records = Vec::new();
        for (id, record) in f["records"].as_object().unwrap() {
            let route = record["route"].as_str().unwrap().trim_matches('/');
            let path = if route.is_empty() {
                "index.md".into()
            } else {
                format!("{route}.md")
            };
            policy["aliases"][id] = json!(format!("/old-{id}/"));
            records.push(json!({"id": id, "path": path, "policy": scope["policy"]}));
            if record["present"] == false {
                continue;
            }
            let title = marker(id);
            let flag = record["visibility"]
                .as_str()
                .map_or(String::new(), |v| format!("{v}: true\n"));
            let claim = if record["claimsPermission"] == true {
                "permission: true\n"
            } else {
                ""
            };
            let mut body = record["text"].as_str().unwrap_or(&title).to_owned();
            match id.as_str() {
                "home" => {
                    for heading in record["headings"].as_array().unwrap() {
                        body.push_str(&format!("\n\n## {}", heading.as_str().unwrap()));
                    }
                    body.push_str("\n\n[Jump](#same-1)\n\n![Figure](./illustration.svg)");
                    body.push_str("\n\n```python\n# literal\nif True:\n    print(\"[still code](one.md)\")\n```");
                    let diagram = marker("diagram.svg");
                    body.push_str(&format!(
                        "\n\n```mermaid\nflowchart TD\nA[\"{diagram}\"] --> B[End]\n```"
                    ));
                }
                "first" | "second" => {
                    body.push_str("\n\n[Back](index.md#same-1)\n\n![Figure](./illustration.svg)")
                }
                "draft" | "denied" => body.push_str(&format!(
                    "\n\n![Figure]({})",
                    f["assets"][id][0].as_str().unwrap()
                )),
                _ => (),
            }
            let text = format!(
                "---\ntitle: {title}\ndate: 2026-12-27\ndescription: About{title}\n{flag}{claim}---\n{body}\n"
            );
            fs::write(docs.join(path), text).unwrap();
        }
        Self {
            root,
            policy,
            request: json!({"scope":scope,"records":records,"agent":true}),
        }
    }

    fn build(&self) -> Output {
        for (name, data) in [("request", &self.request), ("policy", &self.policy)] {
            fs::write(
                self.root.join(format!("operator/{name}.json")),
                data.to_string(),
            )
            .unwrap();
        }
        Command::new(env!("CARGO_BIN_EXE_blodbok"))
            .current_dir(&self.root)
            .args(["build", "project", "--policy", "operator"])
            .output()
            .unwrap()
    }
}

impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

type Tree = BTreeMap<String, Vec<u8>>;

fn tree(root: &Path) -> Tree {
    fn visit(root: &Path, dir: &Path, files: &mut Tree) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, files);
            } else {
                let name = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                files.insert(name, fs::read(path).unwrap());
            }
        }
    }
    let mut files = Tree::new();
    visit(root, root, &mut files);
    files
}

fn cases() -> Vec<Case> {
    let f = fixture();
    let values = |key: &str| {
        f[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
    };
    let mut cases = Vec::new();
    for collection in values("collections") {
        for audience in values("audiences") {
            for mount in values("mounts") {
                cases.push(Case::new(collection, audience, mount));
            }
        }
    }
    assert_eq!(cases.len(), 12);
    cases
}

impl Case {
    fn bundle(&self) -> Tree {
        tree(&self.root.join("operator/dist"))
    }

    fn success(&self, count: usize) -> Tree {
        let out = self.build();
        assert!(
            out.status.success(),
            "NEXT-002@1 governed build must accept agent opt-in"
        );
        assert!(out.stderr.is_empty() && out.stdout == format!("Built {count} pages\n").as_bytes());
        self.bundle()
    }

    fn golden(&self) -> Tree {
        let scope = &self.request["scope"];
        let key = format!(
            "{}_{}",
            scope["collection"].as_str().unwrap(),
            scope["audience"].as_str().unwrap()
        );
        let files =
            tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join("plans/verification/agent-golden"));
        assert_eq!(files.len(), 5);
        files
            .into_iter()
            .map(|(file, bytes)| {
                let text = String::from_utf8(bytes)
                    .unwrap()
                    .replace("\r\n", "\n")
                    .replace("{{scope}}", &key)
                    .replace("{{mount}}", scope["mount"].as_str().unwrap());
                (format!("site/{file}"), text.into_bytes())
            })
            .collect()
    }
}

#[test]
fn agent_index() {
    for mut case in cases() {
        case.request.as_object_mut().unwrap().remove("agent");
        let mut expected = case.success(4);
        case.request["agent"] = json!(true);
        let result = case.success(4);
        for (path, bytes) in case.golden() {
            assert!(expected.insert(path, bytes).is_none());
        }
        assert!(
            result.keys().eq(expected.keys()),
            "NEXT-002@1 endpoint inventory"
        );
        assert!(result == expected, "NEXT-002@1 golden bytes");
        let mount = case.request["scope"]["mount"].as_str().unwrap();
        let ids = links(&result["site/llms.txt"])
            .into_iter()
            .map(|target| {
                let path = target.strip_prefix(mount).unwrap();
                assert!(result.contains_key(&format!("site/{path}")));
                let route = path.strip_suffix("index.md").unwrap();
                fixture()["records"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .find(|(_, d)| d["route"] == format!("/{route}"))
                    .unwrap()
                    .0
                    .clone()
            })
            .collect::<Vec<_>>();
        assert!(ids == ["home", "first", "second"]);
        let sections = std::str::from_utf8(&result["site/llms-full.txt"])
            .unwrap()
            .split("\n---\n\n");
        assert!(
            sections.map(str::as_bytes).eq([
                "site/index.md",
                "site/one/index.md",
                "site/two/index.md"
            ]
            .map(|p| result[p].as_slice()))
        );
    }
}

fn links(bytes: &[u8]) -> Vec<String> {
    Parser::new(std::str::from_utf8(bytes).unwrap())
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                Some(dest_url.into_string())
            }
            _ => None,
        })
        .collect()
}

fn check_links(files: &Tree, mount: &str) {
    for (file, data) in files {
        if !agent_file(file) {
            continue;
        }
        for url in links(data) {
            let target = url.strip_prefix(mount).unwrap();
            let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
            let suffix = if path.is_empty() || path.ends_with('/') {
                "index.html"
            } else {
                ""
            };
            let bytes = &files[&format!("site/{path}{suffix}")];
            if !anchor.is_empty() {
                assert!(
                    std::str::from_utf8(bytes)
                        .unwrap()
                        .contains(&format!("id=\"{anchor}\""))
                );
            }
        }
    }
}

fn resource(path: &str) -> bool {
    path.starts_with("site/assets/media/") || path.starts_with("site/assets/diagram-")
}

fn agent_file(name: &str) -> bool {
    name.ends_with(".md") || matches!(name, "site/llms.txt" | "site/llms-full.txt")
}

impl Case {
    fn document(&self, path: &str) -> PathBuf {
        self.root.join("project/docs").join(path)
    }
    fn replace(&self, path: &str, old: &str, new: &str) {
        let file = self.document(path);
        let source = fs::read_to_string(&file).unwrap();
        assert!(source.contains(old));
        fs::write(file, source.replacen(old, new, 1)).unwrap();
    }
}

#[test]
fn agent_roundtrip() {
    for mount in ["/", "/manual/"] {
        let mut case = Case::new("west", "licensed", mount);
        case.policy["enabled"] = json!(["agent"]);
        for (id, path) in [("heading", "index.md"), ("only-direct", "direct.md")] {
            let name = format!("{id}.svg");
            fs::write(
                case.document(&name),
                format!("<svg><title>{id}</title></svg>"),
            )
            .unwrap();
            case.policy["approvedAssets"]
                .as_array_mut()
                .unwrap()
                .push(json!(name));
            let heading = if path == "index.md" { "# " } else { "" };
            case.replace(
                path,
                "\n---\n",
                &format!("\n---\n{heading}![Image]({name})\n\n"),
            );
        }
        for (page, dest) in [("one.md", "two.md"), ("two.md", "one.md")] {
            let extended = format!(
                "Identical\n\n[Next][same] [same][] [same] ![image][asset] [![asset][]](index.md#same)\n\n[same]: {dest} \"title\"\n[asset]: illustration.svg\n\n    [literal](one.md)\n\n`[code](one.md)`"
            );
            case.replace(page, "Identical", &extended);
        }
        case.replace(
            "index.md",
            "title: MARK_west_licensed_home_END",
            "title: Guide [direct](/direct/) **bold** <tip> `code`",
        );
        case.request["agent"] = json!(false);
        assert!(
            !case
                .success(4)
                .contains_key("site/assets/media/heading.svg")
        );
        case.request["agent"] = json!(true);
        let files = case.success(4);
        for path in ["site/index.md", "site/llms.txt", "site/llms-full.txt"] {
            let escaped = r"Guide \[direct\]\(/direct/\) \*\*bold\*\* \<tip\> \`code\`";
            assert!(std::str::from_utf8(&files[path]).unwrap().contains(escaped));
        }
        let home_path = case.document("index.md");
        let lf = fs::read_to_string(&home_path).unwrap();
        fs::write(&home_path, lf.replace('\n', "\r\n")).unwrap();
        assert!(case.success(4) == files);
        assert_eq!(links(&files["site/llms.txt"]).len(), 3);
        assert!(!links(&files["site/index.md"]).contains(&"/direct/".to_string()));
        check_links(&files, mount);
        let all = &files["site/llms-full.txt"];
        let aggregate = std::str::from_utf8(all).unwrap();
        assert!(aggregate.contains("Start Å") && aggregate.contains("# literal"));
        assert!(aggregate.contains(&format!("]({mount}assets/media/heading.svg)")));
        assert!(files.contains_key("site/assets/media/only-direct.svg"));
        for (file, bytes) in &files {
            if agent_file(file) {
                assert!(!std::str::from_utf8(bytes).unwrap().contains("only-direct"));
            }
        }
        for (page, dest) in [("one", "two"), ("two", "one")] {
            let endpoint = &files[&format!("site/{page}/index.md")];
            let body = std::str::from_utf8(endpoint).unwrap();
            assert!(aggregate.contains(body));
            assert!(body.contains("    [literal](one.md)") && body.contains("`[code](one.md)`"));
            assert!(!body.contains("[same]:") && !body.contains(")[]"));
            let urls = links(endpoint);
            assert!(urls.contains(&format!("{mount}#same")));
            assert_eq!(
                urls.iter()
                    .filter(|u| **u == format!("{mount}{dest}/"))
                    .count(),
                3
            );
        }
        for code in lf.split("```").skip(1).step_by(2) {
            assert!(
                aggregate.contains(code)
                    && std::str::from_utf8(&files["site/index.md"])
                        .unwrap()
                        .contains(code)
            );
        }
        for id in ["same", "same-1"] {
            assert!(
                std::str::from_utf8(&files["site/index.html"])
                    .unwrap()
                    .contains(&format!("id=\"{id}\""))
            );
        }
    }
}

impl Case {
    fn rejected(&self, before: &Tree, expected: &str) -> String {
        let out = self.build();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(out.stderr == format!("blodbok: {expected}\n").as_bytes());
        assert!(self.bundle() == *before);
        assert!(self.root.join("operator/.blodbok-building").exists() == (expected == "E_REPLACE"));
        for path in ["operator/.blodbok-previous", "project/dist"] {
            assert!(!self.root.join(path).exists());
        }
        String::from_utf8(out.stderr)
            .unwrap()
            .trim()
            .strip_prefix("blodbok: ")
            .unwrap()
            .to_string()
    }
}

#[test]
fn agent_direct() {
    for mount in ["/", "/manual/"] {
        let case = Case::new("west", "signed-in", mount);
        case.replace("index.md", "[Jump](#same-1)", "[Jump](one.md)");
        let before = case.success(4);
        assert!(links(&before["site/index.md"]).contains(&format!("{mount}one/")));
        if mount == "/" {
            println!("NEXT-002/direct-twin accepted");
        }
        for target in ["direct.md", "held.md"] {
            case.replace("index.md", "[Jump](one.md)", &format!("[Jump]({target})"));
            let code = case.rejected(&before, "E_LINK");
            if mount == "/" && target == "direct.md" {
                println!("NEXT-002/direct rejected {code}");
            }
            case.replace("index.md", &format!("[Jump]({target})"), "[Jump](one.md)");
        }
        // An unterminated fence may swallow all later pages when joined.
        let home = case.document("index.md");
        let clean = fs::read_to_string(&home).unwrap();
        fs::write(&home, format!("{clean}\n```text\nliteral\n```\n")).unwrap();
        let complete = case.success(4);
        fs::write(&home, format!("{clean}\n```text\nliteral\n")).unwrap();
        case.rejected(&complete, "E_LINK");
    }
}

#[test]
fn agent_collision() {
    for mount in ["/", "/manual/"] {
        let mut case = Case::new("east", "public", mount);
        case.policy["aliases"]["first"] = json!("/free/");
        let before = case.success(4);
        assert!(
            before.contains_key("site/free/index.html") && before.contains_key("site/llms.txt")
        );
        if mount == "/" {
            println!("NEXT-002/collision-twin accepted");
        }
        for alias in [
            "/llms.txt/",
            "/LLMS-Full.TXT/",
            "/one/INDEX.md/nested/",
            "/INDEX.md/",
        ] {
            case.policy["aliases"]["first"] = json!(alias);
            let code = case.rejected(&before, "E_ROUTE");
            if mount == "/" && alias == "/llms.txt/" {
                println!("NEXT-002/collision rejected {code}");
            }
        }
        case.policy["aliases"]["first"] = json!("/free/");
        let first = case.request["records"]
            .as_array()
            .unwrap()
            .iter()
            .position(|r| r["id"] == "first")
            .unwrap();
        for path in ["llms.txt.md", "LLMS-FULL.txt.md", "index.md.md"] {
            assert!(case.success(4) == before);
            case.request["records"][first]["path"] = json!(path);
            fs::rename(case.document("one.md"), case.document(path)).unwrap();
            case.rejected(&before, "E_ROUTE");
            fs::rename(case.document(path), case.document("one.md")).unwrap();
            case.request["records"][first]["path"] = json!("one.md");
        }
    }
}

#[test]
fn agent_fragments_match_the_rendered_page() {
    for mount in ["/", "/manual/"] {
        let mut case = Case::new("east", "public", mount);
        for (link, target) in [
            ("#bb-copy-page", "one/index.html"),
            ("two.md#bb-source", "two/index.html"),
        ] {
            let id = link.split_once('#').unwrap().1;
            fs::write(case.document("one.md"), format!("[View]({link})\n")).unwrap();
            case.policy["enabled"] = json!(["agent", "embeddedSource"]);
            let before = case.success(4);
            let html = std::str::from_utf8(&before[&format!("site/{target}")]).unwrap();
            assert!(html.contains(&format!("id=\"{id}\"")));
            case.policy["enabled"] = json!(["agent"]);
            case.rejected(&before, "E_LINK");
        }
        fs::write(case.document("one.md"), "[View](index.md?x=2#same-1)\n").unwrap();
        let before = case.success(4);
        assert!(links(&before["site/one/index.md"]).contains(&format!("{mount}?x=2#same-1")));
        case.replace("one.md", "same-1", "absent");
        case.rejected(&before, "E_LINK");
        // Unsupported directives stay literal in HTML and Markdown.
        fs::write(
            case.document("one.md"),
            ":::other [View](two.md#absent)\nbody\n:::\n",
        )
        .unwrap();
        let files = case.success(4);
        assert_eq!(links(&files["site/one/index.md"]), [format!("{mount}one/")]);
    }
}

#[test]
fn agent_rejects_ambiguous_html_fragments() {
    for mount in ["/", "/manual/"] {
        let mut case = Case::new("east", "public", mount);
        case.policy["enabled"] = json!(["agent"]);
        fs::write(case.document("one.md"), "[Jump](two.md#shared)\n").unwrap();
        let target = case.document("two.md");
        let body = "## Shared\n\nExample[^different]\n\n[^different]: note\n";
        fs::write(&target, body).unwrap();
        let before = case.success(4);
        let html = std::str::from_utf8(&before["site/two/index.html"]).unwrap();
        assert_eq!(html.matches("id=\"shared\"").count(), 1);
        for file in ["site/one/index.md", "site/llms-full.txt"] {
            assert!(links(&before[file]).contains(&format!("{mount}two/#shared")));
        }
        for label in ["shared", "bb-top"] {
            fs::write(&target, body.replace("different", label)).unwrap();
            case.rejected(&before, "E_LINK");
        }
        // No change to the existing non-export build.
        case.request["agent"] = json!(false);
        assert!(!case.success(4).contains_key("site/llms.txt"));
    }
}

#[test]
fn agent_footnotes_are_page_local() {
    let mut case = Case::new("east", "public", "/manual/");
    case.policy["enabled"] = json!(["agent"]);
    for (name, text) in [("one", "First"), ("two", "Second")] {
        fs::write(
            case.document(&format!("{name}.md")),
            format!("{text}[^x]\n\n[^x]: {text} note\n\n`[^x]`\n"),
        )
        .unwrap();
    }
    let notes = |bytes: &[u8]| {
        let mut refs = Vec::new();
        let mut definitions = Vec::new();
        for event in Parser::new_ext(
            std::str::from_utf8(bytes).unwrap(),
            Options::ENABLE_FOOTNOTES,
        ) {
            match event {
                Event::Start(Tag::FootnoteDefinition(id)) => definitions.push(id.into_string()),
                Event::FootnoteReference(id) => refs.push(id.into_string()),
                _ => {}
            }
        }
        assert_eq!(refs, definitions);
        refs
    };
    let files = case.success(4);
    let ids = notes(&files["site/llms-full.txt"]);
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    for name in ["one", "two"] {
        let page = &files[&format!("site/{name}/index.md")];
        assert_eq!(notes(page).len(), 1);
        assert!(std::str::from_utf8(page).unwrap().contains("`[^x]`"));
    }
    fs::write(case.document("two.md"), "Literal [^x]\n").unwrap();
    let files = case.success(4);
    assert!(notes(&files["site/two/index.md"]).is_empty());
    assert_eq!(notes(&files["site/llms-full.txt"]).len(), 1);
}

#[test]
fn agent_admonition_content() {
    let mut case = Case::new("east", "public", "/manual/");
    case.policy["enabled"] = json!(["agent"]);
    for gap in ["", "\n"] {
        let body = format!(
            ":::note[Example]\n{gap}    [literal](two.md)\n:::\n\n:::tip[Example]\n{gap}[ref]: two.md\n\n[ok][ref]\n:::\n"
        );
        fs::write(case.document("one.md"), body).unwrap();
        let files = case.success(4);
        for path in ["site/one/index.md", "site/llms-full.txt"] {
            let text = std::str::from_utf8(&files[path]).unwrap();
            assert!(text.contains("    [literal](two.md)"));
            assert!(text.contains("[ok](/manual/two/)"));
            assert!(!text.contains("[ref]:"));
        }
        fs::write(case.document("one.md"), ":::tip\nprivate: HIDDEN\n:::\n").unwrap();
        case.rejected(&files, "E_METADATA");
    }
}

#[test]
fn agent_heading_and_caption_roundtrip() {
    let mut case = Case::new("east", "public", "/manual/");
    case.policy["enabled"] = json!(["agent"]);
    fs::write(
        case.document("one.md"),
        "[ref]: two.md\n\n# Getting started\n\n[a](two.md \"A &amp;copy; B\")\n\n[More][ref]\n",
    )
    .unwrap();
    let files = case.success(4);
    for path in ["site/one/index.md", "site/llms-full.txt"] {
        let text = std::str::from_utf8(&files[path]).unwrap();
        assert_eq!(text.matches("# Getting started\n").count(), 1);
        assert!(text.contains("[More](/manual/two/)"));
        assert!(Parser::new(text).any(|event|
            matches!(event, Event::Start(Tag::Link {title, ..}) if title.as_ref() == "A &copy; B")));
    }
    for heading in ["Setext\n---", "## Setext", "---"] {
        fs::write(
            case.document("one.md"),
            format!("Intro\n\n{heading}\n\nNote: Read this.\n"),
        )
        .unwrap();
        let files = case.success(4);
        assert!(
            std::str::from_utf8(&files["site/one/index.md"])
                .unwrap()
                .contains("Note: Read this.")
        );
    }
}

#[test]
fn agent_metadata() {
    let case = Case::new("east", "public", "/manual/");
    let before = case.success(4);
    // Keep input pristine. Inject one field only into the proposed output
    // and exercise the same guard used immediately before site insertion.
    let clean = std::str::from_utf8(&before["site/index.md"]).unwrap();
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_FOOTNOTES;
    let check = |text: &str| agent_guard::check(text, options);
    assert!(clean.contains("# literal"));
    assert!(check(clean).is_ok());
    println!("NEXT-002/metadata-twin accepted");
    let error = check(&format!("{clean}\ninternal: SENSITIVE\n")).unwrap_err();
    assert_eq!(error, "E_METADATA");
    println!("NEXT-002/metadata rejected {error}");
    assert!(check(&format!("{clean}\n```yaml\ninternal: example\n```\n")).is_ok());
    for (old, changed) in [
        ("Start Å", "Start Å\n\ninternal: SENSITIVE"),
        ("Start Å", "Start Å\n\n  PriVate: SENSITIVE"),
        ("Start Å", "Start Å\rprivate: SENSITIVE"),
        ("Start Å", "Start Å\n\n---\ntitle: SENSITIVE\n---"),
        ("Start Å", "Start Å\n\n---\n\ntitle: SENSITIVE\n---"),
        ("Start Å", "Start Å\n\n<b>SENSITIVE</b>"),
        ("# literal", "<!-- SENSITIVE -->"),
        ("description:", "internal: SENSITIVE\ndescription:"),
        ("date: 2026-12-27", "date: 2026-12-27 # SENSITIVE"),
        ("flowchart TD", "flowchart TD %% SENSITIVE"),
    ] {
        case.replace("index.md", old, changed);
        case.rejected(&before, "E_METADATA");
        case.replace("index.md", changed, old);
        assert!(case.success(4) == before);
    }
}

// The host double starts from independently current operator input on
// every request. Its single store is shared by all twelve mounted builds.
const NOW: u64 = 1_798_329_600;

#[derive(Clone, Copy)]
struct Access {
    signed_in: bool,
    entitled: bool,
    expires: u64,
    revoked: bool,
}
const GRANT: Access = Access {
    signed_in: true,
    entitled: true,
    expires: NOW + 30,
    revoked: false,
};

#[derive(Clone, Ord, PartialOrd, Eq, PartialEq)]
struct Key {
    scope: PublicationScope,
    requested: bool,
    enabled: bool,
    destination: String,
    kind: &'static str,
}

impl Key {
    fn new(case: &Case, path: &str) -> Self {
        Self {
            scope: serde_json::from_value(case.policy["scope"].clone()).unwrap(),
            requested: case.request["agent"] == true,
            enabled: case.policy["enabled"]
                .as_array()
                .unwrap()
                .contains(&json!("agent")),
            destination: path.to_owned(),
            kind: match path {
                "site/llms.txt" => "index",
                "site/llms-full.txt" => "aggregate",
                _ if path.ends_with(".md") => "page",
                _ => "resource",
            },
        }
    }
    fn obsolete(&self, current: &Self) -> bool {
        self.scope.collection == current.scope.collection
            && self.scope.mount == current.scope.mount
            && self.scope.audience == current.scope.audience
            && (self.scope != current.scope
                || self.requested != current.requested
                || self.enabled != current.enabled)
    }
}

#[derive(Default)]
struct Host {
    cache: BTreeMap<Key, (Key, Vec<u8>)>,
}

fn manifest(files: &Tree) -> Value {
    serde_json::from_slice(&files["manifest.json"]).unwrap()
}

impl Host {
    fn read(
        &mut self,
        case: &Case,
        files: &Tree,
        path: &str,
        access: Access,
    ) -> Result<Vec<u8>, &'static str> {
        let key = Key::new(case, path);
        let scope = &key.scope;
        if scope.audience != "public"
            && (!access.signed_in
                || access.revoked
                || access.expires <= NOW
                || scope.audience == "licensed" && !access.entitled)
        {
            return Err("E_DENIED");
        }
        let m = manifest(files);
        let stored: PublicationScope = serde_json::from_value(m["scope"].clone()).unwrap();
        stored.verify(scope)?;
        if agent_file(path) {
            let granted = m["records"].as_object().unwrap().iter().any(|(id, d)| {
                d["agent"] == true
                    && d["reason"] == "listed"
                    && case.policy["eligible"]
                        .as_array()
                        .unwrap()
                        .contains(&json!(id))
                    && (key.kind != "page"
                        || d["route"]
                            == format!(
                                "{}{}",
                                scope.mount,
                                path.trim_start_matches("site/")
                                    .trim_end_matches("index.md")
                            ))
            });
            if !key.requested || !key.enabled || !granted {
                return Err("E_DENIED");
            }
        }
        if resource(path) {
            let route = format!("{}{}", scope.mount, path.strip_prefix("site/").unwrap());
            if !m["assets"].as_object().unwrap().iter().any(|(id, d)| {
                d["assets"] == true
                    && d["route"] == route
                    && case.policy["approvedAssets"]
                        .as_array()
                        .unwrap()
                        .contains(&json!(id))
                    && !case.policy["deniedAssets"]
                        .as_array()
                        .is_some_and(|list| list.contains(&json!(id)))
            }) {
                return Err("E_DENIED");
            }
        }
        if let Some((bound, bytes)) = self.cache.get(&key) {
            if bound != &key {
                return Err("E_REVISION");
            }
            return Ok(bytes.clone());
        }
        let bytes = files.get(path).ok_or("E_DENIED")?.clone();
        self.cache.insert(key.clone(), (key, bytes.clone()));
        Ok(bytes)
    }

    fn retire(&mut self, case: &Case) {
        let current = Key::new(case, "");
        let warm = self.cache.clone();
        self.cache.retain(|key, _| !key.obsolete(&current));
        for (key, value) in warm {
            if key.scope.collection != current.scope.collection
                || key.scope.audience != current.scope.audience
                || key.scope.mount != current.scope.mount
            {
                assert!(self.cache.get(&key) == Some(&value));
            } else if key.scope != current.scope
                || key.requested != current.requested
                || key.enabled != current.enabled
            {
                assert!(!self.cache.contains_key(&key));
            }
        }
    }
}

#[test]
fn agent_disabled() {
    let mut host = Host::default();
    for mut case in cases() {
        let enabled = case.success(4);
        for (path, bytes) in enabled.iter().filter(|(name, _)| agent_file(name)) {
            assert!(host.read(&case, &enabled, path, GRANT).unwrap() == *bytes);
        }
        case.request.as_object_mut().unwrap().remove("agent");
        for path in enabled.keys().filter(|path| agent_file(path)) {
            assert!(host.read(&case, &enabled, path, GRANT) == Err("E_DENIED"));
        }
        host.retire(&case);
        let without = case.success(4);
        assert!(!without.keys().any(|p| agent_file(p)));
        assert!(manifest(&without)["records"]["home"]["agent"] == true);
        assert!(
            std::str::from_utf8(&without["site/direct/index.html"])
                .unwrap()
                .contains("id=\"bb-source\"")
        );
        case.request["agent"] = json!(false);
        assert!(case.success(4) == without);
        case.request["agent"] = json!(true);
        assert!(host.read(&case, &enabled, "site/llms.txt", GRANT).is_ok());
        case.policy["enabled"] = json!(["query"]);
        assert!(host.read(&case, &enabled, "site/llms.txt", GRANT) == Err("E_DENIED"));
        host.retire(&case);
        let query = case.success(4);
        let home = &manifest(&query)["records"]["home"];
        assert!(home["query"] == true && home["agent"] == false);
        assert!(query.contains_key("site/index.html") && !query.keys().any(|p| agent_file(p)));
        assert!(host.read(&case, &query, "site/llms.txt", GRANT) == Err("E_DENIED"));
    }
    assert!(host.cache.is_empty());
}

fn allowed_markers(path: &str, bytes: &[u8], allowed: &[String]) -> bool {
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
    [path, &text].into_iter().all(|value| {
        value.match_indices("MARK_").all(|(n, _)| {
            allowed.iter().any(|m| {
                value[n..].starts_with(m)
                    && (path == "site/direct/index.html" || !m.ends_with("_link_END"))
            })
        })
    })
}

// Independently derive the expected active grants, asset edges and markers
// from the fixture, never from the tested output or the cache.
fn valid(case: &Case, files: &Tree, step: &Value) -> bool {
    let f = fixture();
    let m = manifest(files);
    let scope = &case.policy["scope"];
    let mount = scope["mount"].as_str().unwrap();
    let marker = |id: &str| {
        format!(
            "MARK_{}_{}_{id}_END",
            scope["collection"].as_str().unwrap(),
            scope["audience"].as_str().unwrap()
        )
    };
    let mut allowed = Vec::new();
    let revoked = |id: &str| {
        step["denyEverywhere"]
            .as_array()
            .is_some_and(|list| list.contains(&json!(id)))
    };
    let active = |id: &str, set: &str| {
        !revoked(id)
            && f["sets"][set]["allow"]
                .as_array()
                .unwrap()
                .contains(&json!(id))
    };
    let records = f["records"].as_object().unwrap();
    if m["scope"] != *scope
        || scope["source"] != step["source"]
        || scope["policy"] != step["policy"]
        || m["records"].as_object().unwrap().len() != records.len()
        || m.get("offline").is_some()
    {
        return false;
    }
    for (id, row) in records {
        let d = &m["records"][id];
        let route = row["route"].as_str().unwrap().trim_start_matches('/');
        let reason = if !revoked(id) {
            &f["expectedReasons"][id]
        } else if id == "second" {
            &json!("absent")
        } else {
            &json!("policy-denied")
        };
        if d["reason"] != *reason
            || d["route"] != format!("{mount}{route}")
            || files.contains_key(&format!("site/{route}index.html")) != active(id, "reader")
            || files.contains_key(&format!("site/{route}index.md")) != active(id, "visible")
            || files.contains_key(&format!("site/old-{id}/index.html")) != active(id, "visible")
        {
            return false;
        }
        for (surface, set) in f["surfaces"].as_object().unwrap() {
            if surface != "assets" && d[surface] != active(id, set.as_str().unwrap()) {
                return false;
            }
        }
        if active(id, "reader") {
            allowed.push(marker(id));
        }
    }
    let assets = &f["sets"]["reachable"];
    let mut total = 0;
    for name in ["allow", "deny"]
        .into_iter()
        .flat_map(|key| assets[key].as_array().unwrap())
    {
        let id = name.as_str().unwrap();
        let path = if id == "diagram.svg" {
            "assets/diagram-0.svg".into()
        } else {
            format!("assets/media/{id}")
        };
        let d = &m["assets"][id];
        let approved = active(id, "reachable");
        let reason = if approved {
            "approved"
        } else if revoked(id) {
            "unreachable"
        } else {
            f["expectedReasons"][id].as_str().unwrap()
        };
        if d["assets"] != approved
            || d["reason"] != reason
            || d["route"] != format!("{mount}{path}")
            || files.contains_key(&format!("site/{path}")) != approved
        {
            return false;
        }
        if approved {
            let data = &files[&format!("site/{path}")];
            if !String::from_utf8_lossy(data).contains(&marker(id)) {
                return false;
            }
            if id != "diagram.svg" && *data != fs::read(case.document(id)).unwrap() {
                return false;
            }
            allowed.push(marker(id));
        }
        total += 1;
    }
    total == m["assets"].as_object().unwrap().len()
        && files
            .iter()
            .filter(|(p, _)| p.starts_with("site/"))
            .all(|(p, b)| allowed_markers(p, b, &allowed))
}

#[test]
fn agent_controls() {
    let mut case = Case::new("east", "licensed", "/manual/");
    let step = &fixture()["changes"][0];
    let clean = case.success(4);
    assert!(valid(&case, &clean, step));
    for (field, value) in [
        ("/records/first/reason", json!("direct-only")),
        ("/scope/policy", json!("P2")),
        ("/assets/fonts~1regular.woff2/assets", json!(false)),
    ] {
        let mut altered = clean.clone();
        let mut m = manifest(&clean);
        *m.pointer_mut(field).unwrap() = value;
        altered.insert("manifest.json".into(), serde_json::to_vec(&m).unwrap());
        assert!(!valid(&case, &altered, step));
    }
    let mut altered = clean.clone();
    altered
        .get_mut("site/llms-full.txt")
        .unwrap()
        .extend_from_slice(b"MARK_east_licensed_denied_END");
    assert!(!valid(&case, &altered, step));
    let mut dropped_edge = clean.clone();
    let css = dropped_edge.get_mut("site/assets/media/theme.css").unwrap();
    css.truncate(css.iter().position(|b| *b == b'@').unwrap());
    assert!(!valid(&case, &dropped_edge, step));
    let mut host = Host::default();
    let path = "site/llms-full.txt";
    assert!(host.read(&case, &clean, path, GRANT).unwrap() == clean[path]);
    let key = Key::new(&case, path);
    host.cache.get_mut(&key).unwrap().0.scope.source = "S0".into();
    assert!(host.read(&case, &clean, path, GRANT) == Err("E_REVISION"));
    case.request["scope"]["policy"] = json!("P2");
    case.rejected(&clean, "E_POLICY");
    case.request["scope"]["policy"] = json!("P1");
    case.policy["deniedAssets"] = json!(["fonts/regular.woff2"]);
    case.rejected(&clean, "E_ASSET");
    case.policy["deniedAssets"] = json!([]);
    case.policy["approvedAssets"]
        .as_array_mut()
        .unwrap()
        .retain(|id| id != "fonts/regular.woff2");
    case.rejected(&clean, "E_ASSET");
}

impl Case {
    fn advance(&mut self, step: &Value) {
        if step["source"] != self.request["scope"]["source"] {
            fs::remove_file(self.document("two.md")).unwrap();
        }
        let policy = &fixture()["operatorPolicy"][step["policy"].as_str().unwrap()];
        if let Some(revoked) = policy["revoke"].as_array() {
            assert!(self.policy["scope"]["policy"] == policy["parent"]);
            self.policy["eligible"]
                .as_array_mut()
                .unwrap()
                .retain(|id| !revoked.contains(id));
            self.policy["denied"]
                .as_array_mut()
                .unwrap()
                .extend_from_slice(revoked);
        }
        for key in ["source", "policy"] {
            self.request["scope"][key] = step[key].clone();
        }
        self.policy["scope"] = self.request["scope"].clone();
        for record in self.request["records"].as_array_mut().unwrap() {
            record["policy"] = step["policy"].clone();
        }
    }

    fn verify_step(&self, files: &Tree, step: &Value, count: usize) {
        assert!(valid(self, files, step));
        check_links(files, self.request["scope"]["mount"].as_str().unwrap());
        let expected = if count == 0 { 0 } else { count + 2 };
        assert_eq!(files.keys().filter(|p| agent_file(p)).count(), expected);
        if count == 0 {
            return;
        }
        let template = self.golden();
        for path in ["site/index.md", "site/one/index.md", "site/two/index.md"]
            .iter()
            .take(count)
        {
            assert!(files[*path] == template[*path]);
        }
        let index = std::str::from_utf8(&template["site/llms.txt"]).unwrap();
        let full = std::str::from_utf8(&template["site/llms-full.txt"]).unwrap();
        assert!(
            files["site/llms.txt"]
                == index
                    .split_inclusive('\n')
                    .take(count + 2)
                    .collect::<String>()
                    .as_bytes()
        );
        assert!(
            files["site/llms-full.txt"]
                == full
                    .split("\n---\n\n")
                    .take(count)
                    .collect::<Vec<_>>()
                    .join("\n---\n\n")
                    .as_bytes()
        );
    }
}

fn check_access(host: &mut Host, case: &Case, files: &Tree, path: &str) {
    let audience = case.policy["scope"]["audience"].as_str().unwrap();
    for access in [
        Access {
            signed_in: false,
            ..GRANT
        },
        Access {
            revoked: true,
            ..GRANT
        },
        Access {
            expires: NOW,
            ..GRANT
        },
        Access {
            entitled: false,
            ..GRANT
        },
    ] {
        let expected = if audience == "public" || audience == "signed-in" && !access.entitled {
            Ok(files[path].clone())
        } else {
            Err("E_DENIED")
        };
        assert!(host.read(case, files, path, access) == expected);
    }
}

#[test]
fn agent_replacement() {
    let mut fixtures = cases();
    let mut host = Host::default();
    for (n, step) in fixture()["changes"].as_array().unwrap().iter().enumerate() {
        let count = [3, 3, 2, 1, 0][n];
        for case in &mut fixtures {
            let previous = if n > 0 { case.bundle() } else { Tree::new() };
            case.advance(step);
            let paths = |files: &Tree| {
                files
                    .keys()
                    .filter(|p| agent_file(p) || resource(p))
                    .cloned()
                    .collect::<Vec<_>>()
            };
            if let Some(error) = step["error"].as_str() {
                let staging = case.root.join("operator/.blodbok-building");
                fs::create_dir(&staging).unwrap();
                case.rejected(&previous, error);
                fs::remove_dir(staging).unwrap();
                assert!(previous.contains_key("site/index.md"));
                for path in paths(&previous) {
                    assert!(host.read(case, &previous, &path, GRANT) == Err("E_REVISION"));
                    assert!(
                        Host::default().read(case, &previous, &path, GRANT) == Err("E_REVISION")
                    );
                }
            }
            host.retire(case);
            let files = case.success(count + 1);
            if n == 1 {
                assert!(files == previous);
            }
            case.verify_step(&files, step, count);
            for path in paths(&previous) {
                if !files.contains_key(&path) {
                    assert!(host.read(case, &files, &path, GRANT) == Err("E_DENIED"));
                }
            }
            for path in paths(&files) {
                check_access(&mut host, case, &files, &path);
                for _ in 0..2 {
                    assert!(host.read(case, &files, &path, GRANT).unwrap() == files[&path]);
                }
                check_access(&mut host, case, &files, &path);
            }
        }
        // Alternate collections across a single store while all partitions
        // are warm. Check both the retained key and the decoded bytes.
        for pair in fixtures[..6].iter().zip(&fixtures[6..]) {
            for case in [pair.0, pair.1, pair.0, pair.1] {
                let files = case.bundle();
                let path = "site/llms-full.txt";
                if count > 0 {
                    assert!(host.cache.contains_key(&Key::new(case, path)));
                    assert!(host.read(case, &files, path, GRANT).unwrap() == files[path]);
                }
            }
        }
    }
    assert!(host.cache.is_empty());
}
