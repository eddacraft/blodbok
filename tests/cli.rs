use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Project(PathBuf);
static NEXT: AtomicUsize = AtomicUsize::new(0);
impl Project {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "blodbok-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn run(&self, command: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_blodbok"))
            .arg(command)
            .arg(&self.0)
            .output()
            .unwrap()
    }
    fn ok(&self, cmd: &str) {
        let r = self.run(cmd);
        assert!(
            r.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&r.stderr)
        );
    }
    fn write(&self, file: &str, body: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap()
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join(file)).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn init_and_no_clobber() {
    let p = Project::new();
    p.ok("init");
    p.ok("check");
    assert!(!p.0.join("dist").exists());
    assert!(!p.run("demo").status.success());
    p.write("dist/keep", "important");
    assert!(!p.run("build").status.success());
    assert_eq!(p.read("dist/keep"), "important");
}
#[test]
fn full_demo_and_stable_rebuild() {
    let p = Project::new();
    p.ok("demo");
    p.ok("build");
    let text = p.read("dist/index.html");
    assert!(text.contains("assets/media/img/passage.webp") && text.contains("Quick start"));
    assert!(p.read("dist/assets/diagram-0.svg").starts_with("<svg"));
    assert!(p.read("dist/assets/search.json").contains("reading order"));
    p.ok("build");
    assert_eq!(text, p.read("dist/index.html"));
}
#[test]
fn clean_rebuild_removes_stale_content() {
    let p = Project::new();
    p.ok("init");
    p.ok("build");
    p.write("docs/index.md", "# Home");
    p.write(
        "docs/guide.md",
        "---\ndraft: true\n---\n# Unreleased\nprivate draft",
    );
    p.write("docs/.hidden.md", "# Hidden");
    p.ok("build");
    assert!(!p.0.join("dist/guide/index.html").exists());
    assert!(!p.read("dist/assets/search.json").contains("private draft"));
    assert!(!p.read("dist/index.html").contains("Hidden"));
}
#[test]
fn failures_preserve_previous_output() {
    let p = Project::new();
    p.ok("init");
    p.ok("build");
    let original = p.read("dist/index.html");
    for bad in [
        "[bad](missing.md)",
        "![missing](oops.png)",
        "[bad](guide.md#wrong)",
        "[escape](../../outside.md)",
        "[bad](javascript:example)",
        "---\ndraft: typo\n---\n# Title",
        "```mermaid\nnotADiagram\n```",
    ] {
        p.write("docs/index.md", bad);
        let result = p.run("build");
        assert!(!result.status.success(), "{bad}");
        assert!(String::from_utf8_lossy(&result.stderr).contains("index.md"));
        assert_eq!(original, p.read("dist/index.html"));
    }
}
#[test]
fn links_across_levels_and_duplicate_headings() {
    let p = Project::new();
    p.ok("init");
    p.write("docs/index.md", "# Home\n\n[page](api/deep.md#same-1)");
    p.write(
        "docs/api/deep.md",
        "# API\n\n## Same\n## Same\n\n[home](../index.md#home)\n\n![image](../x.svg)",
    );
    p.write("docs/x.svg", "<svg/>");
    p.ok("build");
    let html = p.read("dist/api/deep/index.html");
    assert!(
        html.contains("id=\"same-1\"")
            && html.contains("href=\"../../#home\"")
            && html.contains("../../assets/media/x.svg")
    );
}
#[test]
fn slug_collision_is_rejected() {
    let p = Project::new();
    p.ok("init");
    p.write("docs/guide/index.md", "# Clash");
    assert!(!p.run("check").status.success());
}
#[test]
fn article_escaping_and_metadata() {
    let p = Project::new();
    p.ok("init");
    p.write("docs/index.md","---\r\ntitle: Tea & coffee\r\ndescription:\r\n  A sample.\r\n---\r\n# Title\r\n\r\n<script>alert(1)</script>\r\n\r\n```rust\r\nlet x = \"<tag>\";\r\n```\r\n");
    p.ok("build");
    let html = p.read("dist/index.html");
    assert!(html.contains("Tea &amp; coffee") && html.contains("A sample."));
    assert!(!html.contains("<script>alert") && !html.contains("<tag>"));
}
#[test]
fn supports_theme_and_nested_only_sites() {
    let p = Project::new();
    p.write(
        "blodbok.toml",
        "name='Guide'\ntheme='dark'\nstyles=['style.css']",
    );
    p.write("docs/style.css", ":root{--ink:black}");
    p.write("docs/aps/setup.md", "# First");
    p.ok("build");
    assert!(p.read("dist/index.html").contains("./aps/setup/"));
    let text = p.read("dist/aps/setup/index.html");
    assert!(text.contains("data-theme=\"dark\"") && text.contains("../../assets/media/style.css"));
}
#[cfg(unix)]
#[test]
fn rejects_symlinks() {
    let p = Project::new();
    p.ok("init");
    std::os::unix::fs::symlink("../blodbok.toml", p.0.join("docs/link.md")).unwrap();
    assert!(!p.run("build").status.success());
}

#[test]
fn common_heading_names_work_as_fragments() {
    let p = Project::new();
    p.ok("init");
    p.write(
        "docs/index.md",
        "# Source\n\n## Search\n\n[search](#search)\n",
    );
    p.ok("build");
    assert!(p.read("dist/index.html").contains("<h2 id=\"search\">"));
}

#[test]
fn repeated_diagrams_share_one_asset() {
    let p = Project::new();
    p.ok("init");
    let diagram = "\x60\x60\x60mermaid\nflowchart LR\n A --> B\n\x60\x60\x60";
    p.write("docs/index.md", diagram);
    p.write("docs/guide.md", diagram);
    p.ok("build");
    assert!(p.0.join("dist/assets/diagram-0.svg").exists());
    assert!(!p.0.join("dist/assets/diagram-1.svg").exists());
}

#[test]
fn mounted_pages_keep_their_entire_asset_tree_and_form_action() {
    let p = Project::new();
    p.write("blodbok.toml", "mount='/anvil/'\nlogout='/auth/logout'");
    p.write(
        "docs/overview.md",
        "# Intro\n\n[read](beta/test.md)\n\n![map](map.svg)",
    );
    p.write("docs/map.svg", "<svg/>");
    p.write("docs/beta/test.md", "# Test\n\n[back](../overview.md)");
    p.ok("build");
    let doc = p.read("dist/overview/index.html");
    for v in [
        "data-base=\"/anvil/\"",
        "/anvil/assets/media/map.svg",
        "/anvil/assets/blodbok.js",
        "/anvil/beta/test/",
        "method=\"post\" action=\"/auth/logout\"",
    ] {
        assert!(doc.contains(v), "{v}");
    }
    assert!(
        p.read("dist/beta/test/index.html")
            .contains("href=\"/anvil/overview/\"")
    );
    assert!(p.read("dist/404.html").contains("href=\"/anvil/\""));
    assert!(p.read("dist/index.html").contains("url=/anvil/"));
}
#[test]
fn validate_same_origin_mount_and_logout() {
    let p = Project::new();
    p.ok("init");
    for cfg in [
        "mount='//elsewhere/'",
        "mount='/a/../'",
        "mount='relative'",
        "logout='https://different.example/logout'",
        "logout='//other'",
    ] {
        p.write("blodbok.toml", cfg);
        assert!(!p.run("check").status.success());
    }
}
#[test]
fn unlisted_routes_are_direct_only() {
    let p = Project::new();
    p.ok("init");
    p.write(
        "docs/unlisted.md",
        "---\npublic_unlisted: true\n---\n# Quiet document",
    );
    p.ok("build");
    assert!(p.read("dist/unlisted/index.html").contains("noindex"));
    for file in [
        "dist/index.html",
        "dist/assets/search.json",
        "dist/guide/index.html",
    ] {
        assert!(!p.read(file).contains("Quiet document"))
    }
}

#[test]
fn metadata_is_mount_aware_and_omits_nonpublic_documents() {
    let p = Project::new();
    p.ok("init");
    p.write(
        "blodbok.toml",
        "url='https://example.org/docs'\nlang='en-AU'\nstyles=['theme.css']",
    );
    p.write("docs/theme.css", "body{color:navy}");
    p.write("docs/api/name.md", "# Name");
    p.write("docs/hidden.md", "---\nunlisted: true\n---\n# Unlisted");
    p.write("docs/draft.md", "---\ndraft: true\n---\n# Draft");
    p.ok("build");
    let html = p.read("dist/api/name/index.html");
    assert!(html.contains("lang=\"en-AU\""));
    assert!(html.contains("rel=\"canonical\" href=\"https://example.org/docs/api/name/\""));
    assert!(
        !p.read("dist/hidden/index.html")
            .contains("rel=\"canonical\"")
    );
    let sitemap = p.read("dist/sitemap.xml");
    assert_eq!(sitemap.matches("<loc>").count(), 3);
    assert!(sitemap.contains("<loc>https://example.org/docs/</loc>"));
    assert!(sitemap.contains("<loc>https://example.org/docs/api/name/</loc>"));
    for excluded in ["hidden", "draft", "404"] {
        assert!(!sitemap.contains(excluded))
    }
    let missing = p.read("dist/404.html");
    for needle in [
        "href=\"/docs/assets/media/theme.css\"",
        "href=\"/docs/\"",
        "noindex",
        "en-AU",
    ] {
        assert!(missing.contains(needle));
    }
    p.write("blodbok.toml", "url='https://example.org/'\nmount='/docs/'");
    p.ok("build");
    assert_eq!(p.read("dist/sitemap.xml"), sitemap);
    p.write("blodbok.toml", "");
    p.ok("build");
    assert!(!p.0.join("dist/sitemap.xml").exists());
    assert!(p.0.join("dist/404.html").exists());
}

#[test]
fn metadata_rejects_ambiguous_locations() {
    let p = Project::new();
    p.ok("init");
    for value in [
        "url='relative'",
        "url='https://docs.example/path?query'",
        "url='https://user@example.org'",
        "url='https://docs.example/../doc'",
        "url='http://x/a'\nmount='/b/'",
        "lang='invalid tag'",
    ] {
        p.write("blodbok.toml", value);
        assert!(!p.run("check").status.success(), "{value}");
    }
}

#[test]
fn scoped_tabs_follow_the_folder_and_isolate_sidebar_and_pager() {
    let p = Project::new();
    p.write("blodbok.toml",r#"tabs=[{label="Guide",page="index.md",scope=""},{label="API",page="api/index.md",scope="api/"}]"#);
    p.write("docs/index.md", "# Outside chapter");
    p.write("docs/api/index.md", "# Inside chapter");
    p.write("docs/api/deep/name.md", "# Nested page");
    p.ok("build");
    let page = p.read("dist/api/deep/name/index.html");
    assert!(page.contains(r#"class="selected" href="../../../api/">API"#));
    assert!(page.contains("Inside chapter"));
    assert!(!page.contains("Outside chapter"));
    assert!(!p.read("dist/index.html").contains("Nested page"));
    assert!(p.read("dist/assets/search.json").contains("Nested page"));
    p.write(
        "blodbok.toml",
        r#"tabs=[{label="API",page="api/index.md",scope="api/"}]"#,
    );
    assert!(!p.run("check").status.success());
}
