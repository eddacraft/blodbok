//! Expected routes and grants from the approved transitions. This module
//! never supplies operator inputs to the process.
use super::fixture::{Case, Files};
use pulldown_cmark::{Event, Parser, Tag};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Initial,
    Removed,
    Denied,
    Empty,
    RevokedFirst,
    HistoricalDeny,
    CurrentAssetOff,
    HistoricalAssetOff,
    HistoricalOff,
    CurrentOff,
    OptOut,
}
use State::*;

impl State {
    fn listed(self, old: bool) -> &'static [&'static str] {
        match (self, old) {
            (Empty, _) => &[],
            (Denied, _) | (RevokedFirst, false) => &["home"],
            (HistoricalDeny | RevokedFirst, true) => &["home", "second"],
            (Removed, _) | (_, false) => &["home", "first"],
            _ => &["home", "first", "second"],
        }
    }
}

pub fn manifest(bundle: &Files) -> Value {
    serde_json::from_slice(&bundle["manifest.json"]).unwrap()
}

fn sections<'a>(data: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    data.split(start)
        .skip(1)
        .map(|s| s.split_once(end).unwrap().0)
        .collect()
}

fn links(data: &str) -> Vec<String> {
    Parser::new(data)
        .filter_map(|event| match event {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                Some(dest_url.into_string())
            }
            _ => None,
        })
        .collect()
}

impl Case {
    pub fn checked(&self, state: State) -> Files {
        let files = self.bundle();
        let m = manifest(&files);
        assert!(m["selection"] == self.selection);
        assert_eq!(m["versions"].as_object().unwrap().len(), 2);
        let mut expected = BTreeSet::from([
            ".blodbok-output".to_owned(),
            "manifest.json".to_owned(),
            "site/index.html".to_owned(),
        ]);
        for label in ["v1", "v2"] {
            let checker = Version::new(self, label, state, &files);
            let version = &m["versions"][label];
            checker.decisions(version);
            checker.discovery();
            checker.agents();
            checker.assets();
            checker.html_links();
            expected.extend(
                checker
                    .names()
                    .into_iter()
                    .map(|file| format!("site/{label}/{file}")),
            );
        }
        assert!(
            files.keys().eq(expected.iter()),
            "unexpected version file inventory"
        );
        assert!(
            integrity(self, &files, state),
            "forbidden marker in version output"
        );
        files
    }
}

struct Version<'a> {
    old: bool,
    pair: bool,
    scope: String,
    state: State,
    listed: &'static [&'static str],
    agents: bool,
    root: String,
    prefix: String,
    bundle: &'a Files,
}

impl<'a> Version<'a> {
    fn new(case: &Case, label: &str, state: State, bundle: &'a Files) -> Self {
        let scope = &case.selection["scope"];
        let old = label == "v1";
        Self {
            old,
            pair: case.pair,
            scope: format!(
                "{}-{}",
                scope["collection"].as_str().unwrap(),
                scope["audience"].as_str().unwrap()
            ),
            state,
            listed: state.listed(old),
            agents: !matches!(state, CurrentOff | OptOut | Empty)
                && !(old && state == HistoricalOff),
            root: format!("{}{label}/", scope["mount"].as_str().unwrap()),
            prefix: format!("site/{label}/"),
            bundle,
        }
    }

    fn text(&self, path: &str) -> &str {
        std::str::from_utf8(&self.bundle[&format!("{}{path}", self.prefix)]).unwrap()
    }

    fn route(&self, id: &str) -> &'static str {
        match id {
            "home" => "",
            "first" if self.old => "one/",
            "first" => "moved/",
            "second" => "two/",
            "link" => "direct/",
            _ => unreachable!(),
        }
    }

    fn badge(&self) -> &'static str {
        if self.old { "badge.svg" } else { "icon.svg" }
    }

    fn names(&self) -> BTreeSet<String> {
        let mut files: BTreeSet<_> = [
            "404.html",
            "direct/index.html",
            "assets/blodbok.css",
            "assets/static.css",
            "assets/blodbok.js",
            "assets/mode.js",
            "assets/inter.woff2",
            "assets/Inter-OFL.txt",
            "assets/mark.svg",
            "assets/search.json",
        ]
        .map(String::from)
        .into_iter()
        .collect();
        if self.listed.contains(&"home") {
            files.extend(
                [
                    "assets/media/illustration.svg",
                    "assets/media/theme.css",
                    "assets/media/fonts/regular.woff2",
                    "assets/diagram-0.svg",
                    "sitemap.xml",
                    "rss.xml",
                    "atom.xml",
                ]
                .map(String::from),
            );
        }
        if self.pair && self.listed.contains(&"first") {
            files.insert(format!("assets/media/{}", self.badge()));
        }
        if self.agents {
            files.extend(["llms.txt", "llms-full.txt"].map(String::from));
        }
        for id in self.listed {
            files.insert(format!("{}index.html", self.route(id)));
            files.insert(format!("old-{id}/index.html"));
            if self.agents {
                files.insert(format!("{}index.md", self.route(id)));
            }
        }
        files
    }

    fn decisions(&self, version: &Value) {
        assert_eq!(version["scope"]["mount"], self.root);
        assert!(version.get("offline").is_none());
        let records = version["records"].as_object().unwrap();
        assert_eq!(records.len(), 7);
        for id in [
            "home", "first", "second", "link", "draft", "denied", "removed",
        ] {
            let listed = self.listed.contains(&id);
            let reason = match id {
                _ if listed => "listed",
                "link" => "direct-only",
                "draft" => "draft",
                "removed" | "second" => "absent",
                _ => "policy-denied",
            };
            let record = &records[id];
            assert_eq!(record["reason"], reason);
            if listed || id == "link" {
                assert_eq!(record["route"], format!("{}{}", self.root, self.route(id)));
            }
            for surface in [
                "html",
                "embeddedSource",
                "navigation",
                "pager",
                "search",
                "sitemap",
                "feed",
                "alias",
                "summary",
                "agent",
                "query",
                "edit",
                "offlineDefault",
                "publicEvidence",
                "diagnostics",
            ] {
                let enabled = match surface {
                    "html" | "embeddedSource" => listed || id == "link",
                    "agent" => listed && (self.agents || self.state == OptOut),
                    "query" | "edit" | "offlineDefault" | "publicEvidence" | "diagnostics" => false,
                    _ => listed,
                };
                assert_eq!(record[surface], enabled);
            }
        }
        let inventory = version["assets"].as_object().unwrap();
        assert_eq!(inventory.len(), 8);
        for name in [
            "illustration.svg",
            "theme.css",
            "fonts/regular.woff2",
            "diagram.svg",
            self.badge(),
            "unused.svg",
            "held.svg",
            "orphan.svg",
        ] {
            let path = if name == "diagram.svg" {
                "assets/diagram-0.svg".to_owned()
            } else {
                format!("assets/media/{name}")
            };
            let needed = self.names().contains(&path);
            let decision = &inventory[name];
            assert_eq!(decision["route"], format!("{}{path}", self.root));
            assert_eq!(decision["assets"], needed);
            assert_eq!(
                decision["reason"],
                if needed {
                    "approved"
                } else if name == "held.svg"
                    || (name == self.badge()
                        && (self.state == CurrentAssetOff
                            || self.old && self.state == HistoricalAssetOff))
                {
                    "policy-denied"
                } else {
                    "unreachable"
                }
            );
        }
    }

    fn title(&self, id: &str) -> String {
        let suffix = match (id, self.old) {
            ("home", true) => "-Old",
            ("home", false) => "-New",
            _ => "",
        };
        format!("{}-{id}{suffix}", self.scope)
    }

    fn discovery(&self) {
        let direct = self.text("direct/index.html");
        assert!(
            direct.contains(r#"name="robots" content="noindex""#)
                && direct.contains(&self.title("link"))
        );
        assert!(!direct.contains(r#"rel="canonical""#));
        let rows: Vec<Value> = serde_json::from_str(self.text("assets/search.json")).unwrap();
        let mut hits = BTreeSet::new();
        for hit in &rows {
            let route = hit[0].as_str().unwrap().split('#').next().unwrap();
            let id = self
                .listed
                .iter()
                .find(|id| self.route(id) == route)
                .unwrap();
            assert_eq!(hit[1], self.title(id));
            hits.insert(*id);
        }
        assert!(hits == self.listed.iter().copied().collect());
        if self.listed.is_empty() {
            return;
        }
        let sitemap = sections(self.text("sitemap.xml"), "<loc>", "</loc>");
        let rss = sections(self.text("rss.xml"), "<item>", "</item>");
        let atom = sections(self.text("atom.xml"), "<entry>", "</entry>");
        for count in [sitemap.len(), rss.len(), atom.len()] {
            assert_eq!(count, self.listed.len());
        }
        for id in self.listed {
            let path = self.route(id);
            let route = format!("{}{path}", self.root);
            let canonical = format!("https://docs.example.org{route}");
            let html = self.text(&format!("{path}index.html"));
            assert!(html.contains(&self.title(id)));
            assert_eq!(
                sections(html, r#"rel="canonical" href=""#, "\""),
                [canonical.as_str()]
            );
            assert_eq!(sitemap.iter().filter(|s| **s == canonical).count(), 1);
            assert_eq!(
                rss.iter()
                    .filter(|item| item.contains(&format!("<link>{canonical}</link>")))
                    .count(),
                1
            );
            assert_eq!(
                atom.iter()
                    .filter(|entry| entry.contains(&format!("<id>{canonical}</id>"))
                        && entry.contains(&format!(r#"<link href="{canonical}"/>"#)))
                    .count(),
                1
            );
            let alias = self.text(&format!("old-{id}/index.html"));
            assert!(
                alias.contains(&format!("url={route}\""))
                    && alias.contains(&format!("href=\"{route}\""))
            );
        }
    }

    fn assets(&self) {
        let scope = &self.scope;
        if self.listed.contains(&"home") {
            let html = self.text("index.html");
            for asset in [
                "assets/media/illustration.svg",
                "assets/media/theme.css",
                "assets/diagram-0.svg",
            ] {
                assert!(html.contains(&format!("{}{asset}", self.root)));
            }
            assert_eq!(
                self.text("assets/media/illustration.svg"),
                format!("<svg><title>{scope}-figure</title></svg>\n")
            );
            assert!(
                self.text("assets/diagram-0.svg")
                    .contains(&format!("{scope}-diagram"))
            );
            assert_eq!(
                self.text("assets/media/theme.css"),
                format!(
                    ":root{{--id:{scope}-style}}@font-face{{font-family:F;src:url(\"fonts/regular.woff2\")}}\n"
                )
            );
            assert_eq!(
                self.text("assets/media/fonts/regular.woff2"),
                format!("wOF2{scope}-font")
            );
        }
        if self.pair && self.listed.contains(&"first") {
            let asset = format!("assets/media/{}", self.badge());
            assert!(
                self.text(&format!("{}index.html", self.route("first")))
                    .contains(&format!("{}{asset}", self.root))
            );
            assert_eq!(
                self.text(&asset),
                format!("<svg><title>{scope}-unique</title></svg>\n")
            );
        }
    }

    fn follow(&self, url: &str) {
        let relative = url.strip_prefix(&self.root).unwrap();
        let (path, anchor) = relative.split_once('#').unwrap_or((relative, ""));
        let suffix = if path.is_empty() || path.ends_with('/') {
            "index.html"
        } else {
            ""
        };
        let target = format!("{path}{suffix}");
        assert!(
            self.bundle
                .contains_key(&format!("{}{target}", self.prefix))
        );
        if !anchor.is_empty() {
            assert!(self.text(&target).contains(&format!(r#"id="{anchor}""#)));
        }
    }

    fn html_links(&self) {
        for name in self.names().iter().filter(|p| p.ends_with(".html")) {
            let html = self.text(name);
            // Cross-version navigation is tested separately and is the only exception.
            let local = if let Some((head, rest)) = html.split_once("<nav aria-label=\"Versions\">")
            {
                format!("{head}{}", rest.split_once("</nav>").unwrap().1)
            } else {
                html.to_owned()
            };
            for attr in [" href=\"", " src=\""] {
                for value in sections(&local, attr, "\"") {
                    if value.starts_with('#') {
                        continue;
                    }
                    self.follow(
                        value
                            .strip_prefix("https://docs.example.org")
                            .unwrap_or(value),
                    );
                }
            }
        }
    }

    fn agents(&self) {
        if !self.agents {
            return;
        }
        let root = &self.root;
        let mut index = String::from("# Documentation\n\n");
        let mut pages = Vec::new();
        for id in self.listed {
            let path = self.route(id);
            let title = self.title(id);
            index += &format!("- [{title}]({root}{path}index.md)\n");
            let mut page = format!("# {title}\n\n[Canonical]({root}{path})\n\n");
            if *id == "home" {
                page += &format!(
                    "Start Å\n\n## Same\n\n## Same\n\n[Jump]({root}#same-1)\n\n![Figure]({root}assets/media/illustration.svg)\n\n```mermaid\nflowchart TD\nA[\"{}-diagram\"] --> B[End]\n```\n",
                    self.scope
                );
            } else {
                page += &format!("Identical\n\n[Back]({root}#same-1)\n");
                if *id == "first" && self.pair {
                    page += &format!("\n![Only]({root}assets/media/{})\n", self.badge());
                }
            }
            assert!(
                self.text(&format!("{path}index.md")) == page,
                "agent endpoint differs from template"
            );
            pages.push(page);
        }
        assert!(self.text("llms.txt") == index);
        assert!(self.text("llms-full.txt") == pages.join("\n---\n\n"));
        for name in self
            .names()
            .iter()
            .filter(|p| p.ends_with(".md") || p.starts_with("llms"))
        {
            for url in links(self.text(name)) {
                self.follow(&url);
            }
        }
    }
}

pub fn clean(case: &Case, state: State, files: &Files) -> bool {
    for label in ["v1", "v2"] {
        let view = Version::new(case, label, state, files);
        let mut forbidden = vec![
            "historical.invalid",
            "synthetic.unapproved",
            "-historical",
            "-denied",
            "-draft",
            "-unused",
            "-held",
            "-orphan",
            "-removed",
        ];
        if !view.listed.contains(&"first") {
            forbidden.extend(["-first", "-unique"]);
        }
        if !view.listed.contains(&"second") {
            forbidden.push("-second");
        }
        for (file, bytes) in files
            .iter()
            .filter(|(key, _)| key.starts_with(&view.prefix))
        {
            let text = String::from_utf8_lossy(bytes);
            if forbidden
                .iter()
                .any(|token| file.contains(token) || text.contains(token))
            {
                return false;
            }
            for collection in ["east", "west"] {
                for audience in ["public", "signed-in", "licensed"] {
                    let scope = format!("{collection}-{audience}");
                    if scope != view.scope && (file.contains(&scope) || text.contains(&scope)) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn integrity(case: &Case, files: &Files, state: State) -> bool {
    let actual = manifest(files);
    if actual["selection"]["scope"]["policy"] != case.selection["scope"]["policy"]
        || !clean(case, state, files)
    {
        return false;
    }
    for label in ["v1", "v2"] {
        let version = &actual["versions"][label];
        if version["records"]["link"]["reason"] != "direct-only" {
            return false;
        }
        if state.listed(label == "v1").contains(&"home") {
            let style = format!("site/{label}/assets/media/theme.css");
            let font = format!("site/{label}/assets/media/fonts/regular.woff2");
            let Some(css) = files.get(&style) else {
                return false;
            };
            if !String::from_utf8_lossy(css).contains(r#"url("fonts/regular.woff2")"#)
                || !files.contains_key(&font)
                || version["assets"]["fonts/regular.woff2"]["assets"] != true
            {
                return false;
            }
        }
    }
    true
}

pub fn independent_controls(case: &Case, original: &Files) {
    for change in 0..5 {
        let mut files = original.clone();
        assert!(integrity(case, &files, Initial));
        match change {
            0 | 1 => {
                let mut m = manifest(&files);
                if change == 0 {
                    m["versions"]["v1"]["records"]["link"]["reason"] = Value::from("listed");
                } else {
                    m["selection"]["scope"]["policy"] = Value::from("P2");
                }
                files.insert("manifest.json".into(), serde_json::to_vec(&m).unwrap());
            }
            2 => {
                let css = files.get_mut("site/v2/assets/media/theme.css").unwrap();
                *css = String::from_utf8_lossy(css)
                    .replace(r#"url("fonts/regular.woff2")"#, "")
                    .into_bytes();
            }
            3 => {
                files.remove("site/v1/assets/media/fonts/regular.woff2");
            }
            4 => files
                .get_mut("site/v1/llms-full.txt")
                .unwrap()
                .extend(b"-denied"),
            _ => unreachable!(),
        }
        assert!(!integrity(case, &files, Initial));
    }
}
