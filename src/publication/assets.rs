//! Resolve only the dependencies reached through approved pages. Keep the
//! bytes we checked, so the publication step never reopens source files.
use super::Policy;
use crate::{
    Result,
    markdown::Page,
    site::{self, Sources},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Serialize)]
pub(super) struct Decision {
    route: String,
    reason: &'static str,
    pub(super) assets: bool,
}

type Inventory = BTreeMap<String, Decision>;
type Contents = BTreeMap<String, Vec<u8>>;

// Allocate generated destinations from the full operator inventory, before
// filtering pages. Revoking a page cannot rename another page's diagram.
pub(super) fn diagrams(policy: &Policy) -> BTreeMap<String, String> {
    policy
        .diagrams
        .values()
        .flatten()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .enumerate()
        .map(|(n, id)| (id.clone(), format!("assets/diagram-{n}.svg")))
        .collect()
}

pub(super) fn resolve(
    root: &Path,
    policy: &Policy,
    sources: &Sources,
    generated: BTreeMap<String, String>,
    pages: &[Page],
) -> Result<(Inventory, Contents)> {
    let approved =
        |name: &str| policy.approved_assets.contains(name) && !policy.denied_assets.contains(name);
    let mut paths: BTreeMap<_, _> = sources
        .media
        .iter()
        .map(|id| (id.clone(), format!("assets/media/{id}")))
        .collect();
    let mut queue = BTreeSet::new();
    let mut used = BTreeSet::new();
    let rendered: BTreeSet<_> = sources.diagrams.values().collect();
    if rendered.len() != sources.diagrams.len() {
        return Err("E_ASSET".into());
    }
    for (id, path) in generated {
        if !site::valid(&id) || !id.ends_with(".svg") || paths.contains_key(&id) {
            return Err("E_ASSET".into());
        }
        if rendered.contains(&path) {
            if !approved(&id) {
                return Err("E_ASSET".into());
            }
            used.insert(id.clone());
        }
        paths.insert(id, path);
    }
    for page in pages {
        for style in &page.styles {
            if !style.ends_with(".css") {
                return Err("E_ASSET".into());
            }
            queue.insert(style.clone());
        }
        for (name, retained) in &page.media {
            if !approved(name) {
                return Err("E_ASSET".into());
            }
            if *retained {
                queue.insert(name.clone());
            }
        }
        if !page.diagrams.is_empty() {
            return Err("E_ASSET".into());
        }
    }
    let mut media = BTreeMap::new();
    while let Some(name) = queue.pop_first() {
        if !sources.media.contains(&name) || !approved(&name) {
            return Err("E_ASSET".into());
        }
        if !used.insert(name.clone()) {
            continue;
        }
        let bytes = fs::read(root.join(&name)).map_err(|_| "E_ASSET")?;
        if name.to_lowercase().ends_with(".svg") {
            check_svg(&bytes)?;
        }
        if name.to_lowercase().ends_with(".css") {
            dependencies(&name, &bytes, &mut queue)?;
        }
        media.insert(name, bytes);
    }
    let mut decisions = BTreeMap::new();
    for (name, path) in paths {
        let assets = used.contains(&name);
        let reason = if assets {
            "approved"
        } else if approved(&name) {
            "unreachable"
        } else {
            "policy-denied"
        };
        decisions.insert(
            name,
            Decision {
                route: format!("{}{path}", policy.scope.mount),
                reason,
                assets,
            },
        );
    }
    Ok((decisions, media))
}

// Accept literal local URL tokens and imports. Do not treat URL-shaped
// text in quoted strings as a dependency. Reject indirect fetch syntax.
fn dependencies(name: &str, bytes: &[u8], queue: &mut BTreeSet<String>) -> Result<()> {
    let css = std::str::from_utf8(bytes).map_err(|_| "E_ASSET")?;
    let lower = css.to_ascii_lowercase();
    if [
        "\\",
        "/*",
        "image(",
        "image-set(",
        "src(",
        "local(",
        "@charset",
        "@namespace",
    ]
    .iter()
    .any(|token| lower.contains(token))
    {
        return Err("E_ASSET".into());
    }
    let mut offset = 0;
    while let Some(n) = lower[offset..].find(['\'', '"', '@', '(']) {
        offset += n;
        let tail = &lower[offset..];
        if tail.starts_with(['\'', '"']) {
            let (_, skip) = quoted(&css[offset..])?;
            offset += skip;
            continue;
        }
        if tail.starts_with("@import") {
            offset += "@import".len();
            let rest = css[offset..].trim_start();
            offset = css.len() - rest.len();
            if rest.starts_with(['\'', '"']) {
                let (path, skip) = quoted(rest)?;
                queue.insert(relative(name, path)?);
                offset += skip;
                continue;
            }
            if !lower[offset..].starts_with("url(") {
                return Err("E_ASSET".into());
            }
            offset += 3;
        }
        if lower[offset..].starts_with('(') && lower[..offset].ends_with("url") {
            let (raw, _) = css[offset + 1..].split_once(')').ok_or("E_ASSET")?;
            offset += raw.len() + 2;
            let value = raw.trim();
            let path = if value.starts_with(['\'', '"']) {
                let (path, skip) = quoted(value)?;
                if skip != value.len() {
                    return Err("E_ASSET".into());
                }
                path
            } else {
                value
            };
            queue.insert(relative(name, path)?);
        } else {
            offset += 1;
        }
    }
    Ok(())
}

fn quoted(value: &str) -> Result<(&str, usize)> {
    let quote = value.chars().next().ok_or("E_ASSET")?;
    let (text, _) = value[1..].split_once(quote).ok_or("E_ASSET")?;
    if text.contains(['\r', '\n', '\x0c']) {
        return Err("E_ASSET".into());
    }
    Ok((text, text.len() + 2))
}

fn relative(name: &str, path: &str) -> Result<String> {
    let mut parts: Vec<_> = name.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." => (),
            ".." => {
                parts.pop().ok_or("E_ASSET")?;
            }
            s if site::valid(s) => parts.push(s),
            _ => return Err("E_ASSET".into()),
        }
    }
    Ok(parts.join("/"))
}

// Only standalone SVG resources are supported. Local fragment references
// are needed for the renderer’s arrowheads. This is not a general sanitizer.
pub(super) fn check_svg(bytes: &[u8]) -> Result<()> {
    let svg = std::str::from_utf8(bytes)
        .map_err(|_| "E_ASSET")?
        .to_ascii_lowercase();
    if svg.contains("<!--") || svg.contains("<metadata") {
        return Err("E_METADATA".into());
    }
    if !svg.trim_start().starts_with("<svg")
        || [
            "href",
            "<!",
            "<?",
            "<style",
            "<script",
            "<foreignobject",
            "<animate",
            "&#",
            "\\",
            "@import",
            "image-set(",
        ]
        .iter()
        .any(|token| svg.contains(token))
        || svg
            .split("url(")
            .skip(1)
            .any(|value| !value.starts_with('#'))
    {
        return Err("E_ASSET".into());
    }
    Ok(())
}
