//! Match every logical ID to exactly one decision on each side and one
//! operator binding. Paths translate approved IDs only at the renderer boundary.
use super::{Lock, Selection, history::Documents, portable};
use crate::{
    Result,
    publication::{Policy, Record, Request, Restrictions, Scope, Surface, input, load},
    site,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Current {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    format: String,
    #[serde(deserialize_with = "input::records")]
    versions: Vec<Lock>,
    #[serde(deserialize_with = "input::object")]
    policy: Permissions,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Archive {
    #[serde(deserialize_with = "input::records")]
    snapshots: Vec<Snapshot>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    #[serde(deserialize_with = "input::object")]
    scope: Scope,
    format: String,
    #[serde(deserialize_with = "input::object")]
    lock: Lock,
    #[serde(deserialize_with = "input::records")]
    bindings: Vec<Binding>,
    #[serde(deserialize_with = "input::object")]
    policy: Permissions,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Page,
    Asset,
    Diagram,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    id: String,
    kind: Kind,
    // A missing field must not be mistaken for an explicit null tombstone.
    #[serde(deserialize_with = "Option::deserialize")]
    path: Option<String>,
    #[serde(default)]
    alias: Option<String>,
    #[serde(default)]
    styles: Vec<String>,
    #[serde(default)]
    diagrams: Vec<String>,
}

fn unique<'de, D: Deserializer<'de>, T: Deserialize<'de> + Ord>(
    d: D,
) -> std::result::Result<BTreeSet<T>, D::Error> {
    let items = Vec::<T>::deserialize(d)?;
    let mut set = BTreeSet::new();
    if items.into_iter().any(|id| !set.insert(id)) {
        return Err(serde::de::Error::custom("duplicate grant"));
    }
    Ok(set)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Permissions {
    #[serde(deserialize_with = "unique")]
    grant: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    deny: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    absent: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    approved_assets: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    denied_assets: BTreeSet<String>,
    #[serde(default, deserialize_with = "unique")]
    absent_assets: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    direct_only: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    draft: BTreeSet<String>,
    #[serde(deserialize_with = "unique")]
    enabled: BTreeSet<Surface>,
}

impl Permissions {
    fn validate(&self, bindings: &[Binding]) -> Result<()> {
        let mut pages = BTreeSet::new();
        let mut assets = BTreeSet::new();
        for item in bindings {
            if item.kind == Kind::Page {
                pages.insert(&item.id);
            } else {
                assets.insert(&item.id);
            }
        }
        for (ids, allowed, denied, absent) in [
            (&pages, &self.grant, &self.deny, &self.absent),
            (
                &assets,
                &self.approved_assets,
                &self.denied_assets,
                &self.absent_assets,
            ),
        ] {
            let all = allowed.iter().chain(denied).chain(absent);
            if allowed.len() + denied.len() + absent.len() != ids.len()
                || all.collect::<BTreeSet<_>>() != *ids
            {
                return Err("E_POLICY".into());
            }
        }
        if !self
            .direct_only
            .iter()
            .chain(&self.draft)
            .all(|id| pages.contains(id))
        {
            return Err("E_POLICY".into());
        }
        Ok(())
    }
}

pub(super) struct Projection {
    pub request: Request,
    pub policy: Policy,
    pub restrictions: Restrictions,
}

pub(super) fn classify(
    operator: &Path,
    selection: &Selection,
    docs: &[Documents],
) -> Result<(Current, Archive, Vec<Projection>)> {
    let current: Current = load(&operator.join("current.json"))?;
    let archive: Archive = load(&operator.join("historical.json"))?;
    if current.scope != selection.scope
        || current.format != selection.format
        || current.versions != selection.versions
        || archive.snapshots.len() != selection.versions.len()
    {
        return Err("E_POLICY".into());
    }
    let mut identities = None;
    let mut owners = BTreeMap::new();
    let mut projections = Vec::new();
    for ((lock, snapshot), files) in selection.versions.iter().zip(&archive.snapshots).zip(docs) {
        let mut expected = selection.scope.clone();
        expected.source = lock.commit.clone();
        expected.policy = lock.snapshot.clone();
        if snapshot.lock != *lock
            || snapshot.format != selection.format
            || snapshot.scope != expected
            || lock.snapshot.trim().is_empty()
        {
            return Err("E_POLICY".into());
        }
        let mut ids = BTreeMap::new();
        let mut paths = BTreeSet::new();
        let mut documents = BTreeSet::new();
        for item in &snapshot.bindings {
            let id = &item.id;
            if id.trim().is_empty() || ids.insert(id, item.kind).is_some() {
                return Err("E_POLICY".into());
            }
            let page = item.kind == Kind::Page;
            let tombstone = if page {
                snapshot.policy.absent.contains(id)
            } else {
                snapshot.policy.absent_assets.contains(id)
            };
            if tombstone != item.path.is_none()
                || (!page
                    && (item.alias.is_some()
                        || !item.styles.is_empty()
                        || !item.diagrams.is_empty()))
            {
                return Err("E_POLICY".into());
            }
            let Some(path) = &item.path else {
                continue;
            };
            let folded = path.to_ascii_lowercase();
            if !portable(path)
                || !paths.insert(folded.clone())
                || owners.insert(folded, id).is_some_and(|other| other != id)
            {
                return Err("E_POLICY".into());
            }
            match item.kind {
                Kind::Page if path.ends_with(".md") => (),
                Kind::Asset if site::is_media(path) => (),
                Kind::Diagram if path.ends_with(".svg") => continue,
                _ => return Err("E_POLICY".into()),
            }
            documents.insert(path);
        }
        if identities
            .replace(ids.clone())
            .is_some_and(|previous| previous != ids)
            || !documents.into_iter().eq(files.keys())
        {
            return Err("E_POLICY".into());
        }
        current.policy.validate(&snapshot.bindings)?;
        snapshot.policy.validate(&snapshot.bindings)?;
        projections.push(snapshot.project(selection, &current.policy)?);
    }
    Ok((current, archive, projections))
}

impl Snapshot {
    fn project(&self, selection: &Selection, now: &Permissions) -> Result<Projection> {
        let then = &self.policy;
        let mut scope = self.scope.clone();
        scope.mount = format!("{}{}/", selection.scope.mount, self.lock.destination);
        let enabled: BTreeSet<_> = then.enabled.intersection(&now.enabled).copied().collect();
        let mut policy = Policy {
            scope: scope.clone(),
            eligible: BTreeSet::new(),
            denied: BTreeSet::new(),
            approved_assets: BTreeSet::new(),
            denied_assets: BTreeSet::new(),
            enabled,
            url: selection.origin.clone(),
            edit_url: String::new(),
            offline: false,
            aliases: BTreeMap::new(),
            styles: BTreeMap::new(),
            diagrams: BTreeMap::new(),
        };
        let mut records = Vec::new();
        let mut absent = Vec::new();
        let mut assets = BTreeMap::new();
        for item in self.bindings.iter().filter(|row| row.kind != Kind::Page) {
            if let Some(path) = &item.path {
                let id = &item.id;
                assets.insert(id, (path, item.kind));
                if then.approved_assets.contains(id) && now.approved_assets.contains(id) {
                    policy.approved_assets.insert(path.clone());
                } else {
                    policy.denied_assets.insert(path.clone());
                }
            }
        }
        let mut diagrams = BTreeSet::new();
        for item in self.bindings.iter().filter(|row| row.kind == Kind::Page) {
            let id = &item.id;
            for (references, kind, map) in [
                (&item.styles, Kind::Asset, &mut policy.styles),
                (&item.diagrams, Kind::Diagram, &mut policy.diagrams),
            ] {
                for reference in references {
                    let &(path, actual) = assets.get(reference).ok_or("E_POLICY")?;
                    if actual != kind || (kind == Kind::Diagram && !diagrams.insert(reference)) {
                        return Err("E_POLICY".into());
                    }
                    map.entry(id.clone()).or_default().push(path.clone());
                }
            }
            let Some(path) = item.path.as_ref().filter(|_| !now.absent.contains(id)) else {
                absent.push(id.clone());
                continue;
            };
            if then.grant.contains(id)
                && now.grant.contains(id)
                && policy.enabled.contains(&Surface::Html)
            {
                policy.eligible.insert(id.clone());
            } else {
                policy.denied.insert(id.clone());
            }
            if let Some(alias) = &item.alias {
                policy.aliases.insert(id.clone(), alias.clone());
            }
            records.push(Record {
                id: id.clone(),
                path: path.clone(),
                policy: scope.policy.clone(),
            });
        }
        if diagrams.len()
            != assets
                .values()
                .filter(|(_, kind)| *kind == Kind::Diagram)
                .count()
        {
            return Err("E_POLICY".into());
        }
        let restrictions = Restrictions {
            absent,
            direct_only: then.direct_only.union(&now.direct_only).cloned().collect(),
            draft: then.draft.union(&now.draft).cloned().collect(),
        };
        let request = Request {
            scope,
            records,
            offline: false,
            agent: selection.agent,
        };
        Ok(Projection {
            request,
            policy,
            restrictions,
        })
    }
}
