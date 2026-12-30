//! Governed builds take their complete inventory and policy from the operator.
//! Historical configuration never selects the publication scope or destinations.
mod agent;
mod agent_guard;
mod assets;
pub(crate) mod examples;
pub(crate) mod input;
pub(crate) mod versions;

use crate::{
    Result,
    markdown::Page,
    site::{self, Config, Site, Sources},
};
use blodbok_docs::PublicationScope as Scope;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    path: String,
    policy: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    #[serde(deserialize_with = "input::records")]
    records: Vec<Record>,
    #[serde(default)]
    offline: bool,
    #[serde(default)]
    agent: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Policy {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    eligible: BTreeSet<String>,
    denied: BTreeSet<String>,
    approved_assets: BTreeSet<String>,
    #[serde(default)]
    denied_assets: BTreeSet<String>,
    offline: bool,
    enabled: BTreeSet<Surface>,
    #[serde(default)]
    url: String,
    #[serde(default)]
    edit_url: String,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    #[serde(default)]
    styles: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    diagrams: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Surface {
    Html,
    EmbeddedSource,
    Navigation,
    Pager,
    Search,
    Sitemap,
    Feed,
    Alias,
    Edit,
    Summary,
    Agent,
    Query,
    PublicEvidence,
    Diagnostics,
    OfflineDefault,
}
use Surface::*;

pub(crate) type Grants = BTreeMap<Surface, bool>;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Reason {
    Listed,
    DirectOnly,
    Draft,
    PolicyDenied,
    Absent,
}

#[derive(Serialize)]
struct Decision {
    route: String,
    reason: Reason,
    #[serde(flatten)]
    grants: Grants,
}

#[derive(Serialize)]
struct Manifest {
    scope: Scope,
    records: BTreeMap<String, Decision>,
    assets: BTreeMap<String, assets::Decision>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offline: Option<Redistribution>,
}

// This is a projection for review. It never creates a downloadable bundle.
#[derive(Serialize)]
struct Redistribution {
    records: Vec<String>,
    assets: Vec<String>,
}

// The ordinary scalar reader strips outer quotes and folds continuations.
// Check the original header while quoted hashes and comments are distinct.
// Only a quote at the start of a scalar opens a quoted value.
fn check_comments(header: &str) -> Result<()> {
    let mut quote = None;
    let mut start = false;
    for row in header.lines().skip(1) {
        if row.trim() == "---" {
            break;
        }
        let value = if row.starts_with(char::is_whitespace) || row.is_empty() {
            row.trim_start()
        } else {
            if quote.is_some() || row.starts_with('#') {
                return Err("E_METADATA".into());
            }
            start = true;
            row.split_once(':').ok_or("E_METADATA")?.1.trim_start()
        };
        let mut separated = true;
        let mut chars = value.chars().peekable();
        while let Some(c) = chars.next() {
            match quote {
                Some('"') if c == '\\' => {
                    chars.next();
                }
                Some('\'') if c == '\'' && chars.peek() == Some(&'\'') => {
                    chars.next();
                }
                Some(delimiter) if c == delimiter => quote = None,
                Some(_) => (),
                None if start && matches!(c, '\'' | '"') => quote = Some(c),
                None if c == '#' && separated => return Err("E_METADATA".into()),
                None => (),
            }
            start = false;
            separated = c.is_whitespace();
        }
    }
    if quote.is_some() {
        return Err("E_METADATA".into());
    }
    Ok(())
}

impl Policy {
    fn classify(
        &self,
        id: &str,
        path: &str,
        root: &Path,
        files: &site::Snapshot,
    ) -> Result<(Reason, Option<Page>)> {
        let file = root.join(path);
        if !files.contains_key(&file) {
            return Ok((Reason::Absent, None));
        }
        if !self.eligible.contains(id) {
            return Ok((Reason::PolicyDenied, None));
        }
        let text = fs::read_to_string(file)
            .map_err(|_| "E_METADATA")?
            .replace("\r\n", "\n");
        let (metadata, body) = crate::markdown::frontmatter(&text).map_err(|_| "E_METADATA")?;
        let Some(page) = Page::from_parts(path, &metadata, body).map_err(|_| "E_METADATA")? else {
            return Ok((Reason::Draft, None));
        };
        check_comments(&text[..text.len() - body.len()])?;
        // Embedded source reproduces the original body, including comments
        // omitted from the rendered article. Check before either is emitted.
        const FIELDS: &[&str] = &[
            "title",
            "date",
            "draft",
            "unlisted",
            "public_unlisted",
            "description",
            "sidebar_position",
            "sidebar_label",
            "group",
            "icon",
            "slug",
        ];
        if text.contains("<!--") || metadata.keys().any(|key| !FIELDS.contains(key)) {
            return Err("E_METADATA".into());
        }
        let reason = if page.unlisted {
            Reason::DirectOnly
        } else {
            Reason::Listed
        };
        Ok((reason, Some(page)))
    }

    fn grants(&self, id: &str, reason: Reason, cfg: &Config) -> Grants {
        let listed = reason == Reason::Listed;
        let reader = listed || reason == Reason::DirectOnly;
        let enabled = |s| listed && self.enabled.contains(&s);
        BTreeMap::from([
            (Html, reader),
            (
                EmbeddedSource,
                reader && self.enabled.contains(&EmbeddedSource),
            ),
            (Navigation, enabled(Navigation)),
            (Pager, enabled(Pager)),
            (Search, enabled(Search)),
            (Sitemap, enabled(Sitemap) && !cfg.url.is_empty()),
            (Feed, enabled(Feed) && !cfg.url.is_empty()),
            (Alias, enabled(Alias) && self.aliases.contains_key(id)),
            (Edit, enabled(Edit) && !cfg.edit_url.is_empty()),
            (Summary, enabled(Summary)),
            (Agent, enabled(Agent)),
            (Query, enabled(Query)),
            (PublicEvidence, false),
            (Diagnostics, false),
            (OfflineDefault, false),
        ])
    }
}

pub(crate) fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err("E_POLICY".into());
    }
    let data = fs::read(path).map_err(|_| "E_POLICY")?;
    let input::Object(value) = serde_json::from_slice(&data).map_err(|_| "E_POLICY")?;
    Ok(value)
}

pub(crate) fn directories(project: &Path, operator: &Path) -> Result<(PathBuf, PathBuf)> {
    let project = project.canonicalize().map_err(|_| "E_POLICY")?;
    let operator = operator.canonicalize().map_err(|_| "E_POLICY")?;
    if project.starts_with(&operator) || operator.starts_with(&project) {
        return Err("E_POLICY".into());
    }
    Ok((project, operator))
}

pub(crate) fn build(project: &Path, operator: &Path) -> Result<()> {
    let (project, operator) = directories(project, operator)?;
    let (site, manifest) = prepare(&project, &operator)?;
    publish(&operator, site, &manifest)
}

// Preparation is read-only. A consumer needs the full current decisions,
// including asset reachability, without changing the selected publication.
pub(crate) fn listed(project: &Path, operator: &Path, current: &Scope) -> Result<BTreeSet<String>> {
    let (_, manifest) = current_bundle(project, operator, current)?;
    Ok(manifest
        .records
        .into_iter()
        .filter(|(_, d)| d.reason == Reason::Listed)
        .map(|(id, _)| id)
        .collect())
}

fn current_bundle(project: &Path, operator: &Path, current: &Scope) -> Result<(Site, Manifest)> {
    let (site, manifest) = prepare(project, operator)?;
    manifest.scope.verify(current)?;
    let dist = operator.join("dist");
    let path = dist.join("manifest.json");
    if !dist.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !path.symlink_metadata().is_ok_and(|m| m.is_file())
        || fs::read(path).map_err(|_| "E_REVISION")? != serde_json::to_vec(&manifest)?
    {
        return Err("E_REVISION".into());
    }
    Ok((site, manifest))
}

#[derive(Default)]
struct Restrictions {
    absent: Vec<String>,
    direct_only: BTreeSet<String>,
    draft: BTreeSet<String>,
}

fn prepare(project: &Path, operator: &Path) -> Result<(Site, Manifest)> {
    let request: Request = load(&operator.join("request.json"))?;
    let policy: Policy = load(&operator.join("policy.json"))?;
    let (prepared, manifest) = project_site(project, request, policy, Restrictions::default())?;
    Ok((prepared.finish()?, manifest))
}

// A version switch depends on the final decisions in *other* projections.
// Keep HTML in memory until all selected manifests have been classified.
struct Prepared {
    cfg: Config,
    pages: Vec<Page>,
    sources: Sources,
    site: Site,
}

impl Prepared {
    fn finish(self) -> Result<Site> {
        site::finish(self.cfg, self.pages, self.sources, self.site, None, false)
            .map_err(|_| "E_ROUTE".into())
    }
}

fn project_site(
    project: &Path,
    request: Request,
    policy: Policy,
    restrictions: Restrictions,
) -> Result<(Prepared, Manifest)> {
    let scope = request.scope;
    if scope.policy != policy.scope.policy || !policy.eligible.is_disjoint(&policy.denied) {
        return Err("E_POLICY".into());
    }
    scope.verify(&policy.scope)?;
    let cfg = site::validate(Config {
        url: policy.url.clone(),
        edit_url: policy.edit_url.clone(),
        mount: scope.mount.clone(),
        ..Config::default()
    })
    .map_err(|_| "E_ROUTE")?;
    let root = project.join("docs");
    let mut files = site::Snapshot::new();
    site::record(root.clone(), &mut files).map_err(|_| "E_POLICY")?;
    let mut records = BTreeMap::new();
    for id in restrictions.absent {
        let grants = policy.grants(&id, Reason::Absent, &cfg);
        records.insert(
            id,
            Decision {
                route: String::new(),
                reason: Reason::Absent,
                grants,
            },
        );
    }
    let mut routes = BTreeSet::new();
    let mut pages = Vec::new();
    let mut sources = Sources::default();
    for file in files.keys() {
        let name = file
            .strip_prefix(&root)
            .map_err(|_| "E_ASSET")?
            .to_str()
            .ok_or("E_ASSET")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        if site::is_media(&name) {
            if !site::valid(&name) {
                return Err("E_ASSET".into());
            }
            sources.media.insert(name);
        }
    }
    let generated = assets::diagrams(&policy);
    for Record {
        id,
        path,
        policy: revision,
    } in request.records
    {
        if revision != scope.policy || id.trim().is_empty() || records.contains_key(&id) {
            return Err("E_POLICY".into());
        }
        let url = site::route(&path);
        if !site::valid(&path)
            || !path.ends_with(".md")
            || url.to_lowercase().starts_with("assets/")
            || !routes.insert(url.to_lowercase())
        {
            return Err("E_ROUTE".into());
        }
        let (mut reason, mut candidate) =
            if restrictions.draft.contains(&id) && policy.eligible.contains(&id) {
                (Reason::Draft, None)
            } else {
                policy.classify(&id, &path, &root, &files)?
            };
        if reason == Reason::Listed && restrictions.direct_only.contains(&id) {
            candidate.as_mut().ok_or("E_POLICY")?.unlisted = true;
            reason = Reason::DirectOnly;
        }
        let grants = policy.grants(&id, reason, &cfg);
        let decision = Decision {
            route: format!("{}{url}", scope.mount),
            reason,
            grants,
        };
        if decision.grants[&Html] {
            let mut page = candidate.ok_or("E_POLICY")?;
            page.alias = if decision.grants[&Alias] {
                let alias = &policy.aliases[&id];
                if !alias.starts_with('/')
                    || alias.trim_end_matches('/').to_lowercase()
                        == format!("/{url}").trim_end_matches('/').to_lowercase()
                {
                    return Err("E_ROUTE".into());
                }
                alias.clone()
            } else {
                String::new()
            };
            if !decision.grants[&Summary] {
                page.description.clear();
            }
            page.grants = Some(decision.grants.clone());
            page.styles = policy.styles.get(&id).cloned().unwrap_or_default();
            page.diagrams = policy
                .diagrams
                .get(&id)
                .into_iter()
                .flatten()
                .map(|name| generated[name].clone())
                .collect();
            pages.push(page);
            // Links resolve only to discoverable destinations. A direct
            // reader may still follow its own local fragments.
            if reason == Reason::Listed {
                sources.pages.insert(path);
            }
        }
        records.insert(id, decision);
    }
    let mut site = Site::default();
    let redirects =
        crate::publishing::redirects(&cfg, &pages, &mut routes, &mut site, &mut sources)
            .map_err(|_| "E_ROUTE")?;
    for page in &mut pages {
        page.base = cfg.mount.clone();
        crate::markdown::parse(page, &mut sources).map_err(|e| match e.to_string().as_str() {
            "E_ASSET" => "E_ASSET",
            "E_METADATA" => "E_METADATA",
            _ => "E_LINK",
        })?;
        // The Markdown endpoint retains the entire body, including a leading
        // title whose media the HTML renderer would otherwise discard.
        if request.agent && page.allows(Agent) {
            for retained in page.media.values_mut() {
                *retained = true;
            }
        }
    }
    let (assets, media) = assets::resolve(&root, &policy, &sources, generated, &pages)?;
    let offline = if request.offline {
        if !policy.offline
            || scope.audience != "public"
            || records.is_empty()
            || records
                .values()
                .any(|decision| decision.reason != Reason::Listed)
        {
            return Err("E_REDISTRIBUTE".into());
        }
        Some(Redistribution {
            records: records.keys().cloned().collect(),
            assets: assets
                .iter()
                .filter(|(_, d)| d.assets)
                .map(|(id, _)| id.clone())
                .collect(),
        })
    } else {
        None
    };
    let manifest = Manifest {
        offline,
        scope,
        records,
        assets,
    };
    for (id, bytes) in media {
        if manifest.assets[&id].assets {
            site.files.insert(format!("assets/media/{id}"), bytes);
        }
    }
    site::render_diagrams(&pages, &sources, &mut site, true).map_err(|_| "E_ASSET")?;
    for path in sources.diagrams.values() {
        assets::check_svg(&site.files[path])?;
    }
    crate::publishing::collection_feeds(&cfg, &pages, &mut site).map_err(|_| "E_METADATA")?;
    crate::publishing::redirect_pages(&cfg, &pages, redirects, &mut site);
    if request.agent {
        agent::emit(&manifest, &mut pages, &sources, &mut site)?;
    }
    Ok((
        Prepared {
            cfg,
            pages,
            sources,
            site,
        },
        manifest,
    ))
}

// Swap the restricted manifest and its matching site as one directory.
// The serving root is always the site/ child, never the bundle itself.
fn publish(operator: &Path, site: Site, manifest: &Manifest) -> Result<()> {
    let mut bundle = Site::default();
    for (path, bytes) in site.files {
        bundle.files.insert(format!("site/{path}"), bytes);
    }
    bundle.files.insert(
        "manifest.json".into(),
        serde_json::to_vec(manifest).map_err(|_| "E_POLICY")?,
    );
    bundle.publish(operator).map_err(|_| "E_REPLACE")?;
    println!("Built {} pages", site.count);
    Ok(())
}
