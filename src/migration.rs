use crate::{
    Result,
    markdown::{Visibility, frontmatter, visibility, warn_directives},
    site::{self, Site},
};
use std::{collections::BTreeMap, fmt::Write as _, fs, io::Write, path::Path};

// One site-relative route per line. A redirect does not guarantee fragment
// preservation, so only canonical pages can satisfy a legacy heading check.
pub fn check(site: &Site, list: &str) -> Result<()> {
    let mut checked = 0;
    let mut missing = Vec::new();
    for line in list
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        checked += 1;
        let (path, id) = line.split_once('#').unwrap_or((line, ""));
        let mut key = path.strip_suffix('/').unwrap_or(path).to_owned() + "/";
        if !id.is_empty() {
            key.push('#');
            key.push_str(id)
        }
        if !line.starts_with('/') || path.ends_with("//") || !site.published.contains(&key) {
            missing.push(line)
        }
    }
    if checked == 0 {
        return Err("route inventory contains no paths".into());
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("missing public routes or anchors:\n{}", missing.join("\n")).into())
    }
}

pub fn import(src: &Path, dest: &Path) -> Result<()> {
    if !src.is_dir() || dest.try_exists()? {
        return Err("choose a docs folder and a new destination".into());
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent.canonicalize()?.starts_with(src.canonicalize()?) {
        return Err("destination must be outside the source tree".into());
    }
    let mut files = BTreeMap::new();
    site::record(src.to_path_buf(), &mut files)?;
    let relative = |file: &Path| -> Result<String> {
        Ok(file
            .strip_prefix(src)?
            .to_str()
            .ok_or("invalid Unicode path")?
            .replace(std::path::MAIN_SEPARATOR, "/"))
    };
    let mut categories = BTreeMap::new();
    for file in files.keys().filter(|p| p.ends_with("_category_.json")) {
        let name = relative(file)?;
        let data = fs::read(file).map_err(|e| format!("{name}: {e}"))?;
        let value: serde_json::Value =
            serde_json::from_slice(&data).map_err(|e| format!("{name}: {e}"))?;
        if let Some(label) = value["label"].as_str().map(str::trim) {
            if label.contains(['\r', '\n']) || label.is_empty() {
                return Err(format!("{name}: invalid category label").into());
            }
            // " / " separates sidebar levels, so a label keeps its slash unspaced.
            let flat = label.split(" / ").collect::<Vec<_>>().join("/");
            if flat != label {
                eprintln!("Renamed category {label} to {flat} in {name}")
            }
            categories.insert(file.parent().unwrap(), flat);
        }
    }
    let mut output = BTreeMap::new();
    let mut routes = Vec::new();
    for file in files.keys() {
        let rel = file.strip_prefix(src)?;
        let name = relative(file)?;
        if name.ends_with(".mdx")
            || name.ends_with("_category_.yml")
            || name.ends_with("_category_.yaml")
        {
            return Err(format!(
                "{name}: convert MDX to Markdown or YAML categories to JSON before importing"
            )
            .into());
        }
        let copied = matches!(site::mime(&name),Some(t) if t.starts_with("image/")||t.starts_with("font/")||t.starts_with("text/css"));
        // Refuse a name the build would reject before the destination exists.
        if (name.ends_with(".md") || copied) && !site::valid(&name) {
            return Err(format!(
                "use letters, digits, hyphens, underscores or dots in paths: {name}"
            )
            .into());
        }
        if name.ends_with(".md") {
            let raw = fs::read_to_string(file)
                .map_err(|e| format!("{name}: {e}"))?
                .replace("\r\n", "\n");
            let (meta, body) = frontmatter(&raw).map_err(|e| format!("{name}: {e}"))?;
            warn_directives(&name, body);
            let mut extra = String::new();
            let parent = rel.parent().unwrap();
            if !meta.contains_key("group") && !parent.as_os_str().is_empty() {
                let mut path = src.to_path_buf();
                let labels = parent
                    .iter()
                    .map(|part| {
                        path.push(part);
                        categories
                            .get(path.as_path())
                            .cloned()
                            .unwrap_or_else(|| part.to_string_lossy().replace(['-', '_'], " "))
                    })
                    .collect::<Vec<_>>();
                writeln!(extra, "group: {}", labels.join(" / "))?;
            }
            let id = meta
                .get("slug")
                .or_else(|| meta.get("id"))
                .map(String::as_str)
                .unwrap_or_else(|| rel.file_stem().unwrap().to_str().unwrap());
            let old = if id.starts_with('/') {
                id.to_string()
            } else {
                let dir = name.rsplit_once('/').map_or("", |(d, _)| d);
                format!("/{dir}{}{id}", if dir.is_empty() { "" } else { "/" })
            };
            let canonical = format!("/{}", site::route(&name));
            let old = if id == "index" && !meta.contains_key("slug") {
                canonical.clone()
            } else {
                old
            };
            if !meta.contains_key("slug")
                && old.trim_end_matches('/') != canonical.trim_end_matches('/')
            {
                writeln!(extra, "slug: {old}")?;
            }
            if visibility(&meta).map_err(|e| format!("{name}: {e}"))? == Visibility::Listed {
                let a = old.trim_end_matches('/');
                let b = canonical.trim_end_matches('/');
                if a != b && a.to_lowercase() == b.to_lowercase() {
                    eprintln!(
                        "{name}: case-only alias {old} cannot be emitted. Check {canonical} against deployment routes."
                    );
                    routes.push(canonical)
                } else {
                    routes.push(old)
                }
            }
            let raw = raw.trim_start_matches('\u{feff}');
            let data = if let Some(rest) = raw.strip_prefix("---\n") {
                format!("---\n{extra}{rest}")
            } else {
                format!("---\n{extra}---\n{body}")
            };
            output.insert(rel, data.into_bytes());
        } else if copied {
            output.insert(rel, fs::read(file).map_err(|e| format!("{name}: {e}"))?);
        } else if !file.ends_with("_category_.json") {
            eprintln!("Skipped {name}")
        }
    }
    fs::create_dir(dest)?;
    fs::write(dest.join("blodbok.toml"), "name = \"Documentation\"\n")?;
    let root = dest.join("docs");
    fs::create_dir(&root)?;
    for (rel, data) in output {
        let target = root.join(rel);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::File::create_new(target)?.write_all(&data)?;
    }
    let list = routes.join("\n") + "\n";
    fs::write(dest.join("routes.txt"), &list)?;
    let site = site::compile(dest, None)?;
    check(&site, &list)?;
    println!(
        "Imported {} pages. Review routes.txt against the previous deployment.",
        site.count
    );
    Ok(())
}
