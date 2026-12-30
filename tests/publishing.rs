use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
struct Project(PathBuf);
impl Project {
    fn new(config: &str) -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "blodbok-phase1-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("blodbok.toml"), config).unwrap();
        Self(path)
    }
    fn put(&self, file: &str, body: &str) {
        let file = self.0.join("docs").join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, body).unwrap();
    }
    fn run(&self, args: &[&str], ok: bool) {
        self.stderr(args, ok);
    }
    fn stderr(&self, args: &[&str], ok: bool) -> String {
        let r = Command::new(env!("CARGO_BIN_EXE_blodbok"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            r.status.success(),
            ok,
            "{:?}: {}",
            args,
            String::from_utf8_lossy(&r.stderr)
        );
        String::from_utf8_lossy(&r.stderr).into_owned()
    }
    fn fail(&self, args: &[&str]) -> String {
        self.stderr(args, false)
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join("dist").join(name)).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn migration_and_routes() {
    let p = Project::new("");
    p.put("guide/_category_.json", r#"{"label":"Manual"}"#);
    p.put(
        "guide/api/intro.md",
        "---\nid: previous\n---\n# Intro\n\n## Setup\n",
    );
    p.put(
        "start.md",
        "---\nslug: /\n---\n# Welcome\n\n[Read](/guide/api/previous#setup)",
    );
    p.run(&["migrate", "docs", "new"], true);
    p.run(&["migrate", "docs", "new"], false);
    p.run(&["build", "new"], true);
    let html = fs::read_to_string(p.0.join("new/dist/guide/api/intro/index.html")).unwrap();
    assert!(
        html.contains("<summary>Manual") && html.contains("</summary><details open><summary>api")
    );
    p.run(&["check", "new", "--routes", "new/routes.txt"], true);
    fs::write(p.0.join("old.txt"), "/guide/api/intro/#setup\n/\n").unwrap();
    p.run(&["check", "new", "--routes", "old.txt"], true);
    fs::write(p.0.join("old.txt"), "/guide/api/intro/#deleted").unwrap();
    p.run(&["check", "new", "--routes", "old.txt"], false);
    p.put("extra.mdx", "<Component/>");
    p.run(&["migrate", "docs", "other"], false);
    assert!(!p.0.join("other").exists())
}

#[test]
fn blog_feeds() {
    let p = Project::new("name='News & notes'\nurl='https://example.org/docs/'\nblog='news'");
    for (file, date, title) in [
        ("one", "2024-02-29", "A & B"),
        ("two", "2026-12-26", "C < D"),
    ] {
        p.put(
            &format!("news/{file}.md"),
            &format!("---\ntitle: {title}\ndate: {date}\n---\nContent"),
        );
    }
    p.put("news/secret.md", "---\nunlisted: true\n---\n# Secret");
    p.put("news/draft.md", "---\ndraft: true\n---\n# Secret");
    p.run(&["build"], true);
    for file in ["news/rss.xml", "news/atom.xml", "news/index.html"] {
        let doc = p.read(file);
        let body = doc
            .split_once("<article>")
            .map_or(doc.as_str(), |(_, s)| s.split("</article>").next().unwrap());
        assert!(!body.contains("Secret"));
        assert!(body.find("C &lt; D").unwrap() < body.find("A &amp; B").unwrap());
    }
    assert!(
        p.read("news/rss.xml")
            .contains("Thu, 29 Feb 2024 00:00:00 GMT")
    );
    assert!(
        p.read("news/atom.xml")
            .contains("https://example.org/docs/news/two/")
    );
    p.put(
        "news/bad.md",
        "---\ntitle: Invalid\ndate: 2025-02-29\n---\n",
    );
    p.run(&["build"], false);
    assert!(!p.read("news/rss.xml").contains("Invalid"));
}

#[test]
fn directives_and_edit() {
    let p = Project::new("edit_url='https://github.com/example/site/edit/main/docs/'");
    p.put("a.md","# Title\n\n:::note[Why]\n**Hello**\n:::\n\n```sql tab=\"SQL\"\nSELECT 1\n```\n\n```text tab=\"<b>\"\n:::note\n```");
    p.run(&["build"], true);
    let html = p.read("a/index.html");
    for expected in [
        "markdown-alert-note",
        "<strong>Hello</strong>",
        "data-tab=\"&lt;b&gt;\"",
        "class=\"key\">SELECT",
        "<code>:::note</code>",
        "edit/main/docs/a.md",
    ] {
        assert!(html.contains(expected), "{expected}")
    }
    p.put("b.md", ":::tip\nmissing end");
    p.run(&["check"], false);
}

#[test]
fn aliases() {
    let p = Project::new("mount='/v1/'\n[redirects]\n'/old/'='a.md'");
    p.put("a.md", "# A");
    p.run(&["build"], true);
    let old = p.read("old/index.html");
    for expected in [
        "url=/v1/a/",
        "<title>A</title>",
        r#"<a href="/v1/a/">A</a>"#,
    ] {
        assert!(old.contains(expected), "{expected}")
    }
    p.put("OLD.md", "# Case collision");
    p.run(&["check"], false);
    for key in ["/../x", "/assets/x", "/a", "//host", "/a/index.html/x"] {
        fs::write(
            p.0.join("blodbok.toml"),
            format!("[redirects]\n'{key}'='a.md'"),
        )
        .unwrap();
        p.run(&["check"], false)
    }
}

#[test]
fn slugs_on_unlisted_pages_and_case_variants() {
    let p = Project::new("");
    p.put("index.md", "# Home");
    p.put(
        "secret.md",
        "---\nunlisted: true\nslug: /hidden\n---\n# Secret",
    );
    p.put("guide/intro.md", "---\nslug: /Guide/Intro\n---\n# Intro");
    p.run(&["build"], true);
    assert!(!p.0.join("dist/hidden").exists());
    fs::write(
        p.0.join("blodbok.toml"),
        "[redirects]\n'/gone/'='secret.md'",
    )
    .unwrap();
    let error = p.fail(&["check"]);
    assert!(
        error.contains("secret.md") && error.contains("unlisted"),
        "{error}"
    );
    let old = Project::new("");
    old.put("index.md", "# Home");
    old.put(
        "private.md",
        "---\nunlisted: true\nid: internal\n---\n# Private",
    );
    old.run(&["migrate", "docs", "new"], true);
}

#[test]
fn nested_groups_keep_configured_order() {
    let p = Project::new("groups=['Guides / api','Start']\ncollapsed_groups=['Guides / api']");
    p.put("guides/api/ref.md", "# Ref");
    p.put("start/hello.md", "# Hello");
    p.run(&["build"], true);
    let html = p.read("start/hello/index.html");
    let nav = &html[html.find(r#"id="bb-nav""#).unwrap()..];
    assert!(nav.find("<summary>Guides").unwrap() < nav.find("<summary>Start").unwrap());
    assert!(nav.contains("<details><summary>Api"));
}

#[test]
fn legacy_admonition_titles() {
    let p = Project::new("");
    p.put(
        "a.md",
        "# Title\n\n:::tip Pro tip\nUse the cache.\n:::\n\n:::note[Kept]{.wide}\nBody\n:::\n",
    );
    p.run(&["build"], true);
    let html = p.read("a/index.html");
    for expected in [
        "markdown-alert-tip",
        "<strong>Pro tip</strong>",
        "<strong>Kept</strong>",
    ] {
        assert!(html.contains(expected), "{expected}")
    }
    // The Markdown source view keeps the directives as written.
    let article = html.split("</article>").next().unwrap();
    assert!(!article.split("<article>").nth(1).unwrap().contains(":::"));
    p.put("a.md", "# Title\n\n::::note\nOuter\n::::\n");
    assert!(p.fail(&["check"]).contains("a.md: nested admonitions"));
    p.put("a.md", "# Title\n\n:::note[Title\nBody\n:::\n");
    assert!(
        p.fail(&["check"])
            .contains("a.md: unclosed admonition title")
    );
}

// PILOT-007@1 and PILOT-007-READ@1. Check reader and source independently.
fn migrated_guidance(opener: &str, expected: &str, warning: Option<&str>) {
    let body = format!("# Guide\n\n{opener}\nRead this.\n:::\n");
    check_guidance(&body, expected, warning);
}

fn check_guidance(body: &str, expected: &str, warning: Option<&str>) {
    let p = Project::new("");
    p.put("guide/start.md", body);
    let stderr = p.stderr(&["migrate", "docs", "new"], true);
    if let Some(reason) = warning {
        assert!(
            stderr.contains(&format!("guide/start.md: {reason}")),
            "{body}: {stderr}"
        );
    } else {
        assert!(stderr.is_empty(), "{body}: {stderr}");
    }
    let imported = fs::read_to_string(p.0.join("new/docs/guide/start.md")).unwrap();
    assert!(imported.ends_with(body), "{imported}");
    p.run(&["build", "new"], true);
    let html = fs::read_to_string(p.0.join("new/dist/guide/start/index.html")).unwrap();
    let article = html
        .split_once("<article>")
        .unwrap()
        .1
        .split_once("</article>")
        .unwrap()
        .0;
    assert!(
        article.contains(expected) && article.contains("Read this."),
        "{article}"
    );
    let source = html.split_once(r#"<dialog id="bb-source""#).unwrap().1;
    let body = body.replace('"', "&quot;").replace('\'', "&#39;");
    assert!(source.contains(&format!("<pre>{body}</pre>")), "{source}");
}

#[test]
fn migration_warns_about_unknown_directive_kinds() {
    migrated_guidance(":::warning", "markdown-alert-warning", None);
    migrated_guidance(
        ":::warningg",
        ":::warningg",
        Some("unknown directive kind 'warningg'"),
    );
}

#[test]
fn migration_warns_about_unexpected_title_text() {
    migrated_guidance(":::tip[Warning]{.wide}", "<strong>Warning</strong>", None);
    migrated_guidance(
        ":::tip[Warning] trailing text",
        ":::tip[Warning] trailing text",
        Some("unexpected text after bracketed title"),
    );
}

#[test]
fn migration_distinguishes_title_delimiters_from_trailing_text() {
    migrated_guidance(
        ":::tip[Warning [v2]]{.wide}",
        "<strong>Warning [v2]</strong>",
        None,
    );
    migrated_guidance(
        r#":::tip[Warning]{.wide title="} ]" data-label='a } b'}"#,
        "<strong>Warning</strong>",
        None,
    );
    for opener in [
        ":::tip[Warning] trailing [v2]",
        ":::tip[Warning]{.wide} trailing {text}",
        ":::tip[Warning]{.wide} text",
        ":::tip[Warning] [trailing](text)",
    ] {
        migrated_guidance(
            opener,
            opener,
            Some("unexpected text after bracketed title"),
        );
    }
}

#[test]
fn migration_ignores_brackets_in_title_code_spans() {
    for (opener, rendered) in [
        (":::tip[Use `[`]{.wide}", "Use <code>[</code>"),
        (":::tip[Use `]`]{.wide}", "Use <code>]</code>"),
        (":::tip[``]`x``]{.wide}", "<code>]`x</code>"),
    ] {
        migrated_guidance(opener, rendered, None);
    }
    let bad = ":::tip[Use `[`] trailing text";
    migrated_guidance(bad, bad, Some("unexpected text after bracketed title"));
}

#[test]
fn migration_ignores_brackets_in_link_and_image_titles() {
    for bracket in ["[", "]"] {
        for (prefix, rendered) in [("", "<a href="), ("!", "<img src=")] {
            let title = format!(r#"See {prefix}[manual](https://example.org/ "Type {bracket}")"#);
            migrated_guidance(&format!(":::tip[{title}]{{.wide}}"), rendered, None);
            let bad = format!(":::tip[{title}] trailing text");
            migrated_guidance(&bad, &bad, Some("unexpected text after bracketed title"));
        }
    }
    let bad = ":::tip[Warning](unexpected)";
    migrated_guidance(bad, bad, Some("unexpected text after bracketed title"));
}

#[test]
fn migration_keeps_literal_guidance_and_legacy_titles() {
    migrated_guidance(
        ":::note Legacy title",
        "<strong>Legacy title</strong>",
        None,
    );
    let example = ":::warningg\nRead this.\n:::\n:::tip[Warning] trailing text\nRead this.\n:::";
    check_guidance(
        &format!("# Guide\n\n```text\n{example}\n```\n"),
        &format!("<code>{example}</code>"),
        None,
    );
}

#[test]
fn migration_retains_guidance_structure_errors() {
    for (directive, reason) in [
        (":::warning\nRead this.", "unclosed admonition"),
        (":::tip[Title] trailing\nRead this.", "unclosed admonition"),
        (
            ":::warning\n:::tip[Title] trailing\nRead this.\n:::\n:::",
            "nested admonitions",
        ),
        (
            ":::tip[Warning\nRead this.\n:::",
            "unclosed admonition title",
        ),
        (
            ":::warning\n:::note\nRead this.\n:::\n:::",
            "nested admonitions",
        ),
    ] {
        let p = Project::new("");
        p.put("guide/start.md", &format!("# Guide\n\n{directive}\n"));
        let stderr = p.fail(&["migrate", "docs", "new"]);
        assert!(
            stderr.contains(&format!("guide/start.md: {reason}")),
            "{stderr}"
        );
    }
}

#[test]
fn import_names_files_and_checks_paths_first() {
    let p = Project::new("");
    p.put("a/ok.md", "# Ok");
    p.put("b/tagged.md", "---\ntags:\n- one\n---\n# Tagged");
    let error = p.fail(&["migrate", "docs", "new"]);
    assert!(error.contains("b/tagged.md"), "{error}");
    fs::remove_dir_all(p.0.join("docs/b")).unwrap();
    p.put("a/_category_.json", r#"{"label": }"#);
    let error = p.fail(&["migrate", "docs", "new"]);
    assert!(error.contains("a/_category_.json"), "{error}");
    p.put("a/_category_.json", r#"{"label":"CI / CD"}"#);
    p.put("getting started/intro.md", "# Intro");
    let error = p.fail(&["migrate", "docs", "new"]);
    assert!(error.contains("getting started/intro.md"), "{error}");
    assert!(!p.0.join("new").exists());
    fs::remove_dir_all(p.0.join("docs/getting started")).unwrap();
    p.run(&["migrate", "docs", "new"], true);
    let page = fs::read_to_string(p.0.join("new/docs/a/ok.md")).unwrap();
    assert!(page.contains("group: CI/CD\n"), "{page}");
    p.run(&["build", "new"], true);
    let html = fs::read_to_string(p.0.join("new/dist/a/ok/index.html")).unwrap();
    assert!(html.contains("<summary>CI/CD"));
}

#[test]
fn output_conflicts_name_both_paths() {
    let p = Project::new("[redirects]\n'/a/index.html/x'='a.md'");
    p.put("a.md", "# A");
    let error = p.fail(&["check"]);
    assert!(
        error.contains("a/index.html") && error.contains("a/index.html/x/index.html"),
        "{error}"
    );
    fs::write(p.0.join("blodbok.toml"), "").unwrap();
    p.put("Logo.svg", "<svg/>");
    // Case-insensitive volumes cannot hold both source files.
    if !p.0.join("docs/logo.svg").exists() {
        p.put("logo.svg", "<svg/>");
        let error = p.fail(&["check"]);
        assert!(
            error.contains("Logo.svg") && error.contains("logo.svg"),
            "{error}"
        );
    }
}

#[test]
fn visibility_is_consistent_across_outputs() {
    let settings = "name='News'\nurl='https://example.org/docs/'\nblog='news'\nedit_url='https://github.com/example/site/edit/main/docs/'";
    let p = Project::new(settings);
    p.put(
        "news/public.md",
        "---\ntitle: Public\ndate: 2026-12-27\n---\n# Public",
    );
    for (name, flag) in [
        ("hidden", "unlisted: TRUE"),
        ("hidden2", "public_unlisted: true # internal"),
    ] {
        p.put(&format!("news/{name}.md"),&format!("---\n{flag}\ngroup: HiddenOnly / Label\nslug: /alias-{name}\ntitle: HiddenTitle\ndate: 2026-12-26\n---\n# HiddenTitle"));
    }
    p.put(
        "news/draft.md",
        "---\ndraft: True # skip\n---\n# Not published",
    );
    p.run(&["build"], true);
    for file in [
        "assets/search.json",
        "sitemap.xml",
        "news/rss.xml",
        "news/atom.xml",
        "news/index.html",
        "news/public/index.html",
    ] {
        let content = p.read(file);
        for marker in ["HiddenOnly", "HiddenTitle", "news/hidden", "news/draft"] {
            assert!(!content.contains(marker), "{file} leaked {marker}");
        }
    }
    assert!(
        p.read("news/public/index.html")
            .contains("edit/main/docs/news/public.md")
    );
    for name in ["hidden", "hidden2"] {
        let direct = p.read(&format!("news/{name}/index.html"));
        assert!(direct.contains("noindex") && !direct.contains("edit/main/docs"));
        assert!(!p.0.join(format!("dist/alias-{name}")).exists());
    }
    assert!(!p.read("news/index.html").contains("edit/main/docs"));
    assert!(!p.0.join("dist/news/draft").exists());
    p.run(&["migrate", "docs", "new"], true);
    assert_eq!(
        fs::read_to_string(p.0.join("new/routes.txt"))
            .unwrap()
            .trim(),
        "/news/public"
    );
    fs::write(
        p.0.join("blodbok.toml"),
        format!("{settings}\ntabs=[{{label='Hidden', page='news/hidden.md'}}]"),
    )
    .unwrap();
    assert!(p.fail(&["check"]).contains("unlisted tab"));
}

#[test]
fn invalid_visibility_fails_before_import() {
    let p = Project::new("");
    for flag in [
        "draft: maybe",
        "unlisted: yes",
        "public_unlisted: ",
        "unlisted: true\npublic_unlisted: unknown",
    ] {
        p.put("a.md", &format!("---\n{flag}\n---\n# A"));
        for args in [&["check"][..], &["migrate", "docs", "new"][..]] {
            let err = p.fail(args);
            assert!(
                err.contains("a.md") && err.contains("true or false"),
                "{err}"
            );
        }
        assert!(!p.0.join("new").exists());
    }
}

#[test]
fn audit_only_actual_headings_and_preserve_input_tree() {
    let p = Project::new("");
    p.put(
        "guide/intro.md",
        "---\nslug: /Guide/Intro\n---\n# Intro\n\n#### Fourth\n",
    );
    assert!(p.fail(&["migrate", "docs", "docs/new"]).contains("outside"));
    assert!(!p.0.join("docs/new").exists());
    p.run(&["migrate", "docs", "new"], true);
    let inventory = p.0.join("new/routes.txt");
    assert_eq!(fs::read_to_string(&inventory).unwrap(), "/guide/intro/\n");
    for (path, ok) in [
        ("# no paths", false),
        ("/Guide/Intro/", false),
        ("/guide/intro/#bb-search", false),
        ("/guide/intro/#intro", true),
        ("/guide/intro/#fourth", true),
    ] {
        fs::write(&inventory, path).unwrap();
        p.run(&["check", "new", "--routes", "new/routes.txt"], ok);
    }
}
#[test]
fn public_addresses_can_drop_the_trailing_slash() {
    let settings = "name='A \"B\" & C'\nurl='https://example.org/docs/'\nblog='news'";
    let p = Project::new(&format!("{settings}\ntrailing_slash=false"));
    p.put("index.md", "# Home");
    p.put(
        "guide/start.md",
        "---\ndescription: Say \"hi\"\n---\n# Start \"here\"",
    );
    p.put(
        "news/one.md",
        "---\ntitle: One\ndate: 2026-01-15\n---\nText",
    );
    p.put("quiet.md", "---\nunlisted: true\n---\n# Quiet");
    p.run(&["build"], true);
    let html = p.read("guide/start/index.html");
    for tag in [
        r#"<link rel="canonical" href="https://example.org/docs/guide/start">"#,
        r#"<meta property="og:url" content="https://example.org/docs/guide/start">"#,
        r#"<meta property="og:title" content="Start &quot;here&quot;">"#,
        r#"<meta property="og:description" content="Say &quot;hi&quot;">"#,
        r#"<meta property="og:site_name" content="A &quot;B&quot; &amp; C">"#,
        r#"type="application/rss+xml" title="A &quot;B&quot; &amp; C RSS feed" href="/docs/news/rss.xml">"#,
        r#"type="application/atom+xml" title="A &quot;B&quot; &amp; C Atom feed" href="/docs/news/atom.xml">"#,
    ] {
        assert!(html.contains(tag), "{tag}");
    }
    assert!(!p.read("index.html").contains("og:description"));
    let quiet = p.read("quiet/index.html");
    assert!(!quiet.contains("og:") && !quiet.contains("rss+xml"));
    let map = p.read("sitemap.xml");
    for url in ["docs", "docs/guide/start", "docs/news", "docs/news/one"] {
        assert!(map.contains(&format!("<loc>https://example.org/{url}</loc>")));
    }
    for file in ["news/rss.xml", "news/atom.xml"] {
        let feed = p.read(file);
        assert!(feed.contains("https://example.org/docs/news/one<") && !feed.contains("one/"));
    }
    assert!(
        p.read("news/atom.xml")
            .contains(r#"rel="self" href="https://example.org/docs/news/atom.xml""#)
    );
    fs::write(p.0.join("blodbok.toml"), settings).unwrap();
    p.run(&["build"], true);
    assert!(
        p.read("sitemap.xml")
            .contains("<loc>https://example.org/docs/guide/start/</loc>")
    );
    let origin = "url='https://example.org'\ntrailing_slash=false";
    fs::write(p.0.join("blodbok.toml"), origin).unwrap();
    p.run(&["build"], true);
    let home = p.read("index.html");
    assert!(home.contains(r#"rel="canonical" href="https://example.org/""#));
    assert!(!home.contains("rss+xml"));
    fs::write(p.0.join("blodbok.toml"), "").unwrap();
    p.run(&["build"], true);
    assert!(!p.read("index.html").contains("og:"));
}

#[test]
fn flat_groups_show_pages_without_a_heading() {
    let p = Project::new(
        "groups=['Overview','Guides','Roadmap']\nflat_groups=['overview','Roadmap']\ncollapsed_groups=['Guides']",
    );
    for (file, group) in [("a", "Overview"), ("b", "Guides"), ("c", "Roadmap")] {
        p.put(
            &format!("{file}.md"),
            &format!("---\ngroup: {group}\n---\n# Page {file}"),
        );
    }
    p.run(&["build"], true);
    let html = p.read("a/index.html");
    let nav = html.split_once(r#"id="bb-nav""#).unwrap().1;
    let nav = nav.split_once("</nav>").unwrap().0;
    assert!(!nav.contains("<summary>Overview") && !nav.contains("<summary>Roadmap"));
    assert_eq!(nav.matches("<details").count(), 1);
    assert_eq!(nav.matches("</details>").count(), 1);
    let at = |s: &str| nav.find(s).unwrap();
    assert!(at("Page a") < at("<details>") && at("<details>") < at("Page b"));
    assert!(at("Page b") < at("</details>") && at("</details>") < at("Page c"));
    fs::write(p.0.join("blodbok.toml"), "flat_groups=['A / B']").unwrap();
    p.run(&["check"], false);
}

#[test]
fn footer_text_and_links() {
    let p = Project::new("");
    p.put("index.md", "# Home");
    p.put("guide/start.md", "# Start");
    p.put("quiet.md", "---\nunlisted: true\n---\n# Quiet");
    p.run(&["build"], true);
    assert!(!p.read("index.html").contains("site-footer"));
    fs::write(
        p.0.join("blodbok.toml"),
        "footer_text='© Example & Co'\nfooter_links=[{label='Start <here>',page='guide/start.md'},{label='Source',url='https://example.org/?a=1&b=2'}]",
    )
    .unwrap();
    p.run(&["build"], true);
    assert!(p.read("guide/start/index.html").contains(
        r#"<footer class="site-footer"><div class="wrap"><p>© Example &amp; Co</p><nav aria-label="Footer"><a href="../../guide/start/">Start &lt;here&gt;</a><a href="https://example.org/?a=1&amp;b=2">Source</a></nav></div></footer>"#
    ));
    for bad in [
        "{label='A'}",
        "{label='',page='index.md'}",
        "{label='A',page='index.md',url='https://example.org'}",
        "{label='A',url='http://example.org'}",
        "{label='A',url='javascript:alert(1)'}",
        "{label='A',page='missing.md'}",
        "{label='A',page='quiet.md'}",
        "{label='A',page='index.md',extra='B'}",
    ] {
        fs::write(p.0.join("blodbok.toml"), format!("footer_links=[{bad}]")).unwrap();
        p.run(&["check"], false);
    }
}

#[test]
fn page_links_can_drop_the_trailing_slash() {
    let settings = "tabs=[{label='Guide',page='guide/start.md'}]\nfooter_links=[{label='Next',page='guide/next.md'}]\nredirects={'/old'='guide/start.md'}\ntrailing_slash=false";
    let p = Project::new(&format!("mount='/docs/'\n{settings}"));
    p.put("index.md", "# Home\n\n[Start](guide/start.md)");
    p.put(
        "guide/start.md",
        "# Start\n\n## Setup\n\n[Home](../index.md) [Next](next.md#more) [Old](/old)\n\n![Dot](/dot.svg)",
    );
    p.put("guide/next.md", "# Next\n\n## More");
    p.put(
        "dot.svg",
        "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'/>",
    );
    p.run(&["build"], true);
    let start = p.read("guide/start/index.html");
    for link in [
        r#"class="brand" href="/docs""#,
        r#"class="selected" href="/docs/guide/start""#,
        r#"rel="prev" href="/docs/guide/next""#,
        r#"<a href="/docs">Home</a>"#,
        r#"<a href="/docs/guide/next#more">Next</a>"#,
        r#"<a href="/docs/guide/start">Old</a>"#,
        r#"<nav aria-label="Footer"><a href="/docs/guide/next">"#,
        r#"src="/docs/assets/media/dot.svg""#,
        r#"data-base="/docs/""#,
    ] {
        assert!(start.contains(link), "{link}");
    }
    for file in [
        "index.html",
        "guide/start/index.html",
        "guide/next/index.html",
        "old/index.html",
        "404.html",
    ] {
        let html = p.read(file);
        for link in html.split("href=\"").skip(1) {
            let link = link.split('"').next().unwrap();
            assert!(
                !link.ends_with('/') && !link.contains("/#"),
                "{file}: {link}"
            );
        }
    }
    assert!(
        p.read("old/index.html")
            .contains("0;url=/docs/guide/start\"")
    );
    let index = p.read("assets/search.json");
    for url in ["/docs", "/docs/guide/start", "/docs/guide/start#setup"] {
        assert!(index.contains(&format!("[\"{url}\",")), "{url}");
    }

    // The origin root keeps its slash, with a mount or only a url.
    for root in ["mount='/'", "url='https://example.org'"] {
        fs::write(p.0.join("blodbok.toml"), format!("{root}\n{settings}")).unwrap();
        p.run(&["build"], true);
        let html = p.read("guide/start/index.html");
        assert!(html.contains(r#"class="brand" href="/""#));
        assert!(html.contains(r#"href="/guide/next#more""#));
    }
    // A landing page forwards to the first page.
    fs::remove_file(p.0.join("docs/index.md")).unwrap();
    p.put("guide/start.md", "# Start");
    p.run(&["build"], true);
    assert!(p.read("index.html").contains("0;url=/guide/next\""));
    // Relative links would break without the slash.
    fs::write(p.0.join("blodbok.toml"), "trailing_slash=false").unwrap();
    assert!(p.fail(&["check"]).contains("trailing_slash"));
}
