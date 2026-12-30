use crate::{
    Result,
    markdown::{self, Page},
    render::{self, esc},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub name: String,
    pub edit_url: String,
    pub blog: String,
    pub redirects: BTreeMap<String, String>,
    pub version: String,
    pub theme: String,
    pub logo: String,
    pub styles: Vec<String>,
    pub groups: Vec<String>,
    pub tabs: Vec<Tab>,
    pub repo: String,
    pub url: String,
    pub lang: String,
    pub mount: String,
    pub logout: String,
    pub collapsed_groups: Vec<String>,
    pub flat_groups: Vec<String>,
    pub trailing_slash: Option<bool>,
    pub footer_text: String,
    pub footer_links: Vec<FooterLink>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FooterLink {
    pub label: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub scope: Option<String>,
    pub label: String,
    pub page: String,
}

impl Config {
    // Public address of a page, for metadata, feeds and the sitemap. The slash
    // of a bare origin always stays.
    pub fn address(&self, path: &str) -> String {
        let full = format!("{}{path}", self.url);
        if self.trailing_slash == Some(false)
            && let Some(short) = full.strip_suffix('/')
            && short
                .split_once("://")
                .is_some_and(|(_, rest)| rest.contains('/'))
        {
            return short.into();
        }
        full
    }

    // Relative links need the slash, so only a mounted site can drop it. The
    // local preview has no mount and keeps it.
    pub fn direct(&self) -> bool {
        self.trailing_slash == Some(false) && !self.mount.is_empty()
    }

    // Link to a page from any other page of the site.
    pub fn link(&self, base: &str, path: &str) -> String {
        page_link(base, path, self.direct())
    }

    // The most specific folder wins. An empty scope collects remaining pages.
    pub fn section(&self, path: &str) -> Option<usize> {
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(i, tab)| {
                let scope = tab.scope.as_ref()?;
                path.starts_with(scope).then_some((scope.len(), i))
            })
            .max()
            .map(|(_, i)| i)
    }
}

#[derive(Default)]
pub struct Site {
    pub published: BTreeSet<String>,
    pub files: BTreeMap<String, Vec<u8>>,
    pub count: usize,
    pub diagrams: usize,
}

const MARKER: &str = ".blodbok-output";
const STAMP: &[u8] = b"blodbok generated output v1\n";

impl Site {
    // Only retire a directory we own. Stage beside dist for same-volume renames.
    pub fn publish(&self, dir: &Path) -> Result<()> {
        let target = dir.join("dist");
        let old = dir.join(".blodbok-previous");
        let temp = dir.join(".blodbok-building");
        let existing = target.try_exists()?;
        if existing
            && (target.is_symlink()
                || !target.is_dir()
                || (target.read_dir()?.next().is_some()
                    && fs::read(target.join(MARKER)).as_deref().ok() != Some(STAMP)))
        {
            return Err("refusing to overwrite an unrelated dist directory".into());
        }
        if old.try_exists()? || temp.try_exists()? {
            return Err("unfinished or concurrent build. Inspect .blodbok-previous and .blodbok-building before retrying".into());
        }
        fs::create_dir(&temp)?;
        let stage = (|| -> Result<()> {
            for (path, bytes) in &self.files {
                let dest = temp.join(path);
                fs::create_dir_all(dest.parent().unwrap())?;
                fs::write(dest, bytes)?;
            }
            fs::write(temp.join(MARKER), STAMP)?;
            if existing {
                fs::rename(&target, &old)?
            }
            if let Err(e) = fs::rename(&temp, &target) {
                if existing {
                    fs::rename(&old, &target)?
                }
                return Err(e.into());
            }
            Ok(())
        })();
        if stage.is_err() {
            let _ = fs::remove_dir_all(&temp);
        }
        stage?;
        if existing {
            fs::remove_dir_all(old)?
        }
        Ok(())
    }
}

pub type Snapshot = BTreeMap<PathBuf, (SystemTime, u64)>;
pub(crate) fn record(path: PathBuf, entries: &mut Snapshot) -> Result<()> {
    let m = path.symlink_metadata()?;
    if m.is_symlink() {
        return Err(format!("symlink not supported: {}", path.display()).into());
    }
    if m.is_dir() {
        for item in fs::read_dir(path)? {
            let item = item?;
            if !item.file_name().to_string_lossy().starts_with('.') {
                record(item.path(), entries)?
            }
        }
    } else if m.is_file() {
        entries.insert(path, (m.modified()?, m.len()));
    }
    Ok(())
}

pub fn snapshot(dir: &Path) -> Result<Snapshot> {
    let mut files = BTreeMap::new();
    record(dir.join("blodbok.toml"), &mut files)
        .map_err(|e| format!("{}: {e}", dir.join("blodbok.toml").display()))?;
    record(dir.join("docs"), &mut files)
        .map_err(|e| format!("{}: {e}", dir.join("docs").display()))?;
    Ok(files)
}

pub fn route(name: &str) -> String {
    let stem = name.strip_suffix(".md").unwrap_or(name);
    if stem == "index" {
        String::new()
    } else if let Some(folder) = stem.strip_suffix("/index") {
        format!("{folder}/")
    } else {
        format!("{stem}/")
    }
}

pub fn prefix(url: &str) -> String {
    if url.is_empty() {
        "./".into()
    } else {
        "../".repeat(url.matches('/').count())
    }
}

// The slash of the origin root always stays.
pub fn page_link(base: &str, path: &str, direct: bool) -> String {
    let full = format!("{base}{path}");
    match full.strip_suffix('/') {
        Some(short) if direct && !short.is_empty() => short.into(),
        _ => full,
    }
}

#[derive(Default)]
pub struct Sources {
    pub direct: bool,
    pub aliases: BTreeMap<String, String>,
    pub pages: BTreeSet<String>,
    pub media: BTreeSet<String>,
    pub diagrams: BTreeMap<String, String>,
}

pub fn mime(file: &str) -> Option<&'static str> {
    Some(
        match file.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "avif" => "image/avif",
            "png" => "image/png",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "ico" => "image/x-icon",
            "woff2" => "font/woff2",
            "woff" => "font/woff",
            "css" => "text/css; charset=utf-8",
            "html" => "text/html; charset=utf-8",
            "js" => "text/javascript; charset=utf-8",
            "xml" => "application/xml; charset=utf-8",
            "json" => "application/json",
            "txt" => "text/plain; charset=utf-8",
            _ => return None,
        },
    )
}

// Restrict generated file names to portable paths. This also keeps URL and
// filesystem traversal rules in agreement on all supported platforms.
pub(crate) fn valid(name: &str) -> bool {
    name.split('/').all(|s| {
        !s.starts_with('.')
            && !s.ends_with('.')
            && !s.is_empty()
            && s.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
    })
}

// A public base consists of an HTTP(S) origin and the site's mount.
// Support DNS names, IPv4 and development ports without a URL runtime.
fn public_base(cfg: &mut Config) -> Result<()> {
    if cfg.url.is_empty() {
        return Ok(());
    }
    let address = cfg
        .url
        .strip_prefix("https://")
        .or_else(|| cfg.url.strip_prefix("http://"))
        .ok_or("url must start with https:// or http://")?;
    let (authority, path) = address.split_once('/').unwrap_or((address, ""));
    let host = if let Some((host, port)) = authority.split_once(':') {
        if port.parse::<u16>().unwrap_or(0) == 0 || !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid url port".into());
        }
        host
    } else {
        authority
    };
    if host.len() > 253
        || host.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err("invalid url host".into());
    }
    let path = path.strip_suffix('/').unwrap_or(path);
    if address.contains("//") || (!path.is_empty() && !valid(path)) {
        return Err("invalid url path".into());
    }
    if !path.is_empty() {
        let mount = format!("/{path}/");
        if !cfg.mount.is_empty() && cfg.mount != mount {
            return Err("url path must match mount".into());
        }
        cfg.mount = mount;
    } else if cfg.mount.is_empty() {
        cfg.mount = "/".into();
    }
    let origin = &cfg.url[..cfg.url.len() - address.len() + authority.len()];
    cfg.url = format!("{origin}{}", cfg.mount);
    Ok(())
}

fn config(dir: &Path) -> Result<Config> {
    let cfg: Config = toml::from_str(&fs::read_to_string(dir.join("blodbok.toml"))?)
        .map_err(|e| format!("blodbok.toml: {e}"))?;
    validate(cfg)
}

pub(crate) fn validate(mut cfg: Config) -> Result<Config> {
    if cfg.name.trim().is_empty() {
        cfg.name = "Documentation".into()
    }
    if cfg.theme.is_empty() {
        cfg.theme = "light".into()
    }
    if !matches!(cfg.theme.as_str(), "light" | "dark" | "system") {
        return Err("theme must be light, dark or system".into());
    }
    if !cfg.repo.is_empty() && !cfg.repo.starts_with("https://") {
        return Err("repo must be an HTTPS URL".into());
    }
    if !cfg.mount.is_empty()
        && cfg.mount != "/"
        && !(cfg.mount.starts_with('/')
            && cfg.mount.ends_with('/')
            && cfg.mount.len() > 2
            && valid(&cfg.mount[1..cfg.mount.len() - 1]))
    {
        return Err("mount must be an absolute URL path ending in /".into());
    }
    if !cfg.logout.is_empty() && !(cfg.logout.starts_with('/') && valid(&cfg.logout[1..])) {
        return Err("logout must be a same-origin path".into());
    }
    if cfg.lang.is_empty() {
        cfg.lang = "en".into()
    }
    if !cfg.lang.split('-').enumerate().all(|(i, part)| {
        (1..=8).contains(&part.len())
            && part
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
    }) {
        return Err("invalid language tag".into());
    }
    if !cfg.edit_url.is_empty()
        && !(cfg.edit_url.starts_with("https://github.com/")
            && cfg.edit_url.ends_with('/')
            && valid(cfg.edit_url[19..].trim_end_matches('/')))
    {
        return Err("edit_url must be an HTTPS GitHub folder ending in /".into());
    }
    if !cfg.blog.is_empty() && (!valid(&cfg.blog) || cfg.url.is_empty() || cfg.blog.contains('/')) {
        return Err("blog requires a folder name and a public url".into());
    }
    if cfg.flat_groups.iter().any(|g| g.contains(" / ")) {
        return Err("flat_groups accepts top-level groups only".into());
    }
    for link in &cfg.footer_links {
        if link.label.trim().is_empty() || link.page.is_empty() == link.url.is_empty() {
            return Err("a footer link needs a label and either a page or a url".into());
        }
        if !link.url.is_empty() && !link.url.starts_with("https://") {
            return Err("footer urls must use HTTPS".into());
        }
    }
    public_base(&mut cfg)?;
    if cfg.trailing_slash == Some(false) && cfg.mount.is_empty() {
        return Err("trailing_slash = false requires a url or a mount".into());
    }
    Ok(cfg)
}

pub(crate) fn is_media(name: &str) -> bool {
    (name.ends_with(".txt")
        && name
            .rsplit('/')
            .next()
            .is_some_and(|s| s.starts_with("OFL-")))
        || matches!(
            name.rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "svg"
                | "avif"
                | "gif"
                | "webp"
                | "ico"
                | "css"
                | "woff"
                | "woff2"
        )
}

pub fn compile(dir: &Path, live: Option<u64>) -> Result<Site> {
    let inputs = snapshot(dir)?;
    let mut cfg = config(dir)?;
    // Development is always a single site at loopback root, without host controls.
    if live.is_some() {
        cfg.mount.clear();
        cfg.url.clear();
        cfg.logout.clear();
    }
    let root = dir.join("docs");
    let mut sources = Sources {
        direct: cfg.direct(),
        ..Sources::default()
    };
    let mut site = Site::default();
    let mut routes = BTreeSet::new();
    let mut pages = Vec::new();
    for path in inputs.keys() {
        let Ok(rel) = path.strip_prefix(&root) else {
            continue;
        };
        let name = rel
            .to_str()
            .ok_or("use UTF-8 file names")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        if !valid(&name) {
            return Err(format!(
                "use letters, digits, hyphens, underscores or dots in paths: {name}"
            )
            .into());
        }
        if name.ends_with(".md") {
            let text = fs::read_to_string(path)
                .map_err(|e| format!("{name}: {e}"))?
                .replace("\r\n", "\n");
            if let Some(page) = Page::new(&name, &text).map_err(|e| format!("{name}: {e}"))? {
                let url = page.url.to_lowercase();
                if url.starts_with("assets/") || !routes.insert(url) {
                    return Err(format!("reserved or duplicate URL for {name}").into());
                }
                sources.pages.insert(name);
                pages.push(page);
            }
        } else if is_media(&name) {
            site.files
                .insert(format!("assets/media/{name}"), fs::read(path)?);
            sources.media.insert(name);
        } else if name.ends_with(".mdx") {
            return Err(format!("{name}: MDX is not supported. Use plain Markdown").into());
        }
    }
    if pages.is_empty() {
        return Err("no published .md pages in docs/".into());
    }
    if cfg
        .styles
        .iter()
        .any(|s| !s.to_ascii_lowercase().ends_with(".css"))
    {
        return Err("styles must point to CSS files".into());
    }
    if !cfg.logo.is_empty() && !mime(&cfg.logo).is_some_and(|m| m.starts_with("image/")) {
        return Err("logo must point to an image".into());
    }
    for s in cfg.styles.iter().chain([&cfg.logo]) {
        if !s.is_empty() && !sources.media.contains(s) {
            return Err(format!("missing theme asset: {s}").into());
        }
    }
    crate::publishing::blog(&cfg, &mut pages, &mut sources, &mut routes, &mut site)?;
    let redirects =
        crate::publishing::redirects(&cfg, &pages, &mut routes, &mut site, &mut sources)?;
    let scoped = cfg.tabs.iter().any(|t| t.scope.is_some());
    let mut seen = BTreeSet::new();
    for tab in &cfg.tabs {
        if scoped {
            let scope = tab
                .scope
                .as_deref()
                .ok_or("set scope on all tabs or none")?;
            if !scope.is_empty() && !scope.strip_suffix('/').is_some_and(valid) {
                return Err("tab scope must be a folder prefix ending in / or empty".into());
            }
            if !seen.insert(scope) {
                return Err("duplicate tab scope".into());
            }
        }
        if pages.iter().any(|p| p.path == tab.page && p.unlisted) {
            return Err(format!("unlisted tab page: {}", tab.page).into());
        }
        if !sources.pages.contains(&tab.page) {
            return Err(format!("unknown tab page: {}", tab.page).into());
        }
    }
    for link in cfg.footer_links.iter().filter(|l| !l.page.is_empty()) {
        if !sources.pages.contains(&link.page)
            || pages.iter().any(|p| p.path == link.page && p.unlisted)
        {
            return Err(format!("unknown or unlisted footer page: {}", link.page).into());
        }
    }
    if scoped {
        for (i, tab) in cfg.tabs.iter().enumerate() {
            if cfg.section(&tab.page) != Some(i) {
                return Err(format!("tab target outside its scope: {}", tab.page).into());
            }
        }
    }
    for page in &mut pages {
        if scoped && cfg.section(&page.path).is_none() {
            return Err(format!("no tab covers {}", page.path).into());
        }
        page.base = if cfg.mount.is_empty() {
            prefix(&page.url)
        } else {
            cfg.mount.clone()
        };
        markdown::parse(page, &mut sources).map_err(|e| format!("{}: {e}", page.path))?;
    }
    crate::publishing::redirect_pages(&cfg, &pages, redirects, &mut site);
    render_diagrams(&pages, &sources, &mut site, false)?;
    finish(cfg, pages, sources, site, live, !routes.contains(""))
}

pub(crate) fn render_diagrams(
    pages: &[Page],
    sources: &Sources,
    site: &mut Site,
    private: bool,
) -> Result<()> {
    for (code, name) in &sources.diagrams {
        let svg = crate::diagram::render(code, private).map_err(|e| {
            let path = pages
                .iter()
                .find(|p| p.html.contains(name))
                .map_or("unknown", |p| p.path.as_str());
            format!("{path}: {e}")
        })?;
        site.files.insert(name.clone(), svg);
    }
    Ok(())
}

pub(crate) fn finish(
    cfg: Config,
    mut pages: Vec<Page>,
    sources: Sources,
    mut site: Site,
    live: Option<u64>,
    landing: bool,
) -> Result<Site> {
    let lookup: BTreeMap<_, _> = pages.iter().map(|p| (p.url.as_str(), &p.ids)).collect();
    for p in &pages {
        for (url, anchor) in &p.fragments {
            if !lookup
                .get(url.as_str())
                .is_some_and(|ids| ids.contains(anchor))
            {
                return Err(format!("{}: missing heading /{url}#{anchor}", p.path).into());
            }
        }
    }
    // Configured names ignore case. An unlisted parent takes the place of its
    // first listed child.
    let order: Vec<_> = cfg.groups.iter().map(|g| g.to_lowercase()).collect();
    let rank = |path: &str| {
        order
            .iter()
            .position(|g| g == path)
            .or_else(|| {
                order.iter().position(|g| {
                    g.strip_prefix(path)
                        .is_some_and(|rest| rest.starts_with(" / "))
                })
            })
            .unwrap_or(usize::MAX)
    };
    pages.sort_by_cached_key(|p| {
        let lower = p.group.to_lowercase();
        let mut end = 0;
        (
            p.group
                .split(" / ")
                .zip(lower.split(" / "))
                .enumerate()
                .map(|(i, (label, part))| {
                    end += part.len() + if i > 0 { 3 } else { 0 };
                    (rank(&lower[..end]), label.to_owned())
                })
                .collect::<Vec<_>>(),
            !p.url.is_empty(),
            p.order,
            p.path.clone(),
        )
    });
    site.count = pages.len();
    site.diagrams = sources.diagrams.len();
    if landing {
        site.published.insert("/".into());
        let base = if cfg.mount.is_empty() {
            "./"
        } else {
            &cfg.mount
        };
        let home = pages
            .iter()
            .find(|p| !p.unlisted)
            .ok_or("no listed landing page")?;
        let url = esc(&cfg.link(base, &home.url));
        site.files.insert("index.html".into(),format!(r#"<!doctype html><html lang="{}"><meta charset="utf-8"><meta http-equiv="refresh" content="0;url={url}"><title>{}</title><a href="{url}">Open documentation</a></html>"#,cfg.lang,esc(&cfg.name)).into_bytes());
    }
    for p in pages.iter().filter(|p| !p.unlisted) {
        site.published.insert(format!("/{}", p.url));
        for id in &p.headings {
            site.published.insert(format!("/{}#{id}", p.url));
        }
    }
    render::output(&mut site, &cfg, &pages, live)?;
    // No generated file may also need to be a directory on any platform.
    let mut names = BTreeMap::new();
    for file in site.files.keys() {
        if let Some(other) = names.insert(file.to_lowercase(), file) {
            return Err(format!("output paths differ only by case: {other} and {file}").into());
        }
    }
    for (lower, file) in &names {
        for (i, _) in lower.match_indices('/') {
            if let Some(other) = names.get(&lower[..i]) {
                return Err(format!("output file {other} is also a folder for {file}").into());
            }
        }
    }
    Ok(site)
}
