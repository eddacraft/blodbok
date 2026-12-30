//! Whole-set builds. Each destination is one child of the operator mount.
mod history;
mod policy;
use super::{
    Manifest, Page, Result, Scope, Site, Surface::Navigation, directories, input, load,
    project_site, site,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    path::Path,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    format: String,
    default: String,
    origin: String,
    #[serde(default)]
    agent: bool,
    #[serde(deserialize_with = "input::records")]
    versions: Vec<Lock>,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Lock {
    label: String,
    destination: String,
    reference: String,
    object: String,
    commit: String,
    tree: String,
    snapshot: String,
}

impl Selection {
    fn routes(&self) -> Result<()> {
        let mut destinations = BTreeSet::new();
        let mut labels = BTreeSet::new();
        for lock in &self.versions {
            for part in [&lock.label, &lock.destination] {
                if !portable(part) || part.contains('/') {
                    return Err("routing E_ROUTE".into());
                }
            }
            let name = lock.destination.to_ascii_lowercase();
            if !route(&name)
                || !destinations.insert(name)
                || !labels.insert(lock.label.to_ascii_lowercase())
            {
                return Err("routing E_ROUTE".into());
            }
        }
        if !self.versions.iter().any(|lock| lock.label == self.default) {
            return Err("classification E_POLICY".into());
        }
        Ok(())
    }
}

pub(crate) fn run(mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let repo = args.next().ok_or("E_POLICY")?;
    let flag = args.next();
    let private = args.next().ok_or("E_POLICY")?;
    if flag.as_deref() != Some(OsStr::new("--policy")) || args.next().is_some() {
        return Err("E_POLICY".into());
    }
    let (repo, operator) = directories(Path::new(&repo), Path::new(&private))?;
    let selection: Selection =
        load(&operator.join("versions.json")).map_err(|_| "classification E_POLICY")?;
    selection.routes()?;
    selection
        .scope
        .verify(&selection.scope)
        .map_err(|code| format!("classification {code}"))?;
    if selection.origin.is_empty() || !selection.scope.mount.is_ascii() {
        return Err("routing E_ROUTE".into());
    }
    let history = history::resolve(&repo, &operator, &selection).map_err(|error| {
        match error.to_string().as_str() {
            "E_REVISION" => "resolution E_REVISION",
            "E_POLICY" => "classification E_POLICY",
            "E_ROUTE" => "routing E_ROUTE",
            _ => "resolution E_HISTORY",
        }
    })?;
    let (current, archive, projections) =
        policy::classify(&operator, &selection, &history.versions)
            .map_err(|_| "classification E_POLICY")?;
    let mut sites = Vec::new();
    let mut versions = BTreeMap::new();
    for (index, ((lock, docs), projection)) in selection
        .versions
        .iter()
        .zip(history.versions)
        .zip(projections)
        .enumerate()
    {
        // Check the entire destination namespace, even if a reserved output
        // (notably Markdown) is disabled for this particular generation.
        for record in &projection.request.records {
            let path = site::route(&record.path);
            if !path.is_empty() && !route(&path) {
                return Err("routing E_ROUTE".into());
            }
        }
        for alias in projection.policy.aliases.values() {
            if !alias.strip_prefix('/').is_some_and(route) {
                return Err("routing E_ROUTE".into());
            }
        }
        let project = history
            .workspace
            .materialize(index, docs)
            .map_err(|_| "resolution E_HISTORY")?;
        let (site, manifest) = project_site(
            &project,
            projection.request,
            projection.policy,
            projection.restrictions,
        )
        .map_err(|error| match error.to_string().as_str() {
            "E_ROUTE" => "routing E_ROUTE",
            "E_ASSET" => "classification E_ASSET",
            "E_METADATA" => "classification E_METADATA",
            "E_LINK" => "classification E_LINK",
            _ => "classification E_POLICY",
        })?;
        sites.push(site);
        versions.insert(lock.label.clone(), manifest);
    }
    let manifest = Generation {
        selection,
        lock_digest: history.digest,
        current,
        archive,
        versions,
    };
    let mut bundle = Site::default();
    bundle
        .files
        .insert("site/index.html".into(), manifest.entry().into_bytes());
    for (lock, mut prepared) in manifest.selection.versions.iter().zip(sites) {
        manifest.connect(&lock.label, &mut prepared.pages)?;
        let site = prepared.finish().map_err(|_| "routing E_ROUTE")?;
        for (path, bytes) in site.files {
            bundle
                .files
                .insert(format!("site/{}/{path}", lock.destination), bytes);
        }
    }
    bundle.files.insert(
        "manifest.json".into(),
        serde_json::to_vec(&manifest).map_err(|_| "classification E_POLICY")?,
    );
    bundle
        .publish(&operator)
        .map_err(|_| "replacement E_REPLACE")?;
    println!("Built {} versions", manifest.versions.len());
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Generation {
    selection: Selection,
    lock_digest: String,
    current: policy::Current,
    archive: policy::Archive,
    versions: BTreeMap<String, Manifest>,
}

fn route(path: &str) -> bool {
    let path = path.strip_suffix('/').unwrap_or(path).to_ascii_lowercase();
    portable(&path)
        && !path
            .split('/')
            .any(|part| matches!(part, "index.html" | "index.md"))
        && !matches!(
            path.split('/').next(),
            Some(
                "assets"
                    | "404.html"
                    | "llms.txt"
                    | "llms-full.txt"
                    | "sitemap.xml"
                    | "rss.xml"
                    | "atom.xml"
            )
        )
}

fn portable(path: &str) -> bool {
    path.is_ascii()
        && site::valid(path)
        && path.split('/').all(|part| {
            let name = part.split('.').next().unwrap().to_ascii_uppercase();
            !matches!(name.as_str(), "NUL" | "CON" | "PRN" | "AUX")
                && !matches!(
                    name.as_bytes(),
                    [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
                )
        })
}

fn home(version: &Manifest) -> Option<&str> {
    version
        .records
        .values()
        .find(|d| d.grants[&Navigation] && d.route == version.scope.mount)
        .map(|d| d.route.as_str())
}

impl Generation {
    fn entry(&self) -> String {
        let label = &self.selection.default;
        let body = match home(&self.versions[label]) {
            Some(route) => format!(
                r#"<meta http-equiv="refresh" content="0;url={route}"><a href="{route}">Open {label}</a>"#
            ),
            None => "<p>Documentation unavailable</p>".to_owned(),
        };
        format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="robots" content="noindex">{body}</html>"#
        )
    }

    fn connect(&self, current: &str, pages: &mut [Page]) -> Result<()> {
        let source = &self.versions[current];
        let ids: BTreeMap<_, _> = source
            .records
            .iter()
            .filter(|(_, d)| d.grants[&Navigation])
            .map(|(id, d)| (d.route.as_str(), id))
            .collect();
        for page in pages.iter_mut().filter(|page| page.allows(Navigation)) {
            let route = format!("{}{}", source.scope.mount, page.url);
            let id = *ids.get(route.as_str()).ok_or("classification E_POLICY")?;
            let mut links = Vec::new();
            for lock in &self.selection.versions {
                let label = &lock.label;
                let target = &self.versions[label];
                let record = target.records.get(id).ok_or("classification E_POLICY")?;
                // Labels and routes consist exclusively of validated path components.
                let link = if label == current {
                    format!(r#"<strong aria-current="page">{label}</strong>"#)
                } else if record.grants[&Navigation] {
                    format!(r#"<a href="{}">{label}</a>"#, record.route)
                } else {
                    let mut missing = format!("<span>{label} unavailable</span>");
                    if let Some(route) = home(target) {
                        missing += &format!(r#" <a href="{route}">{label} home</a>"#);
                    }
                    missing
                };
                links.push(link);
            }
            page.version_switch = format!(
                "\n    <nav aria-label=\"Versions\">Versions · {}</nav>",
                links.join(" · ")
            );
        }
        Ok(())
    }
}
