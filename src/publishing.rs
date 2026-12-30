use crate::{
    Result,
    markdown::Page,
    publication::Surface,
    render::esc,
    site::{Config, Site, Sources, prefix, valid},
};
use std::{collections::BTreeSet, fmt::Write};

// Routes and link aliases are claimed before parsing. The pages themselves
// wait for parsed titles: see redirect_pages.
pub fn redirects(
    cfg: &Config,
    pages: &[Page],
    routes: &mut BTreeSet<String>,
    site: &mut Site,
    sources: &mut Sources,
) -> Result<Vec<(String, String, usize)>> {
    let mut aliases = Vec::new();
    for (old, target) in &cfg.redirects {
        let i = pages
            .iter()
            .position(|p| p.path == *target)
            .ok_or_else(|| format!("redirect {old} has unknown target {target}"))?;
        if pages[i].unlisted {
            return Err(format!("redirect {old} targets unlisted page {target}").into());
        }
        aliases.push((old.clone(), i));
    }
    // An unlisted page gains no extra route. Its slug applies once it is listed.
    for (i, p) in pages
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.alias.is_empty() && p.allows(Surface::Alias))
    {
        let slug = if p.alias.starts_with('/') {
            p.alias.clone()
        } else {
            format!(
                "/{}{}",
                p.path
                    .rsplit_once('/')
                    .map_or(String::new(), |(d, _)| format!("{d}/")),
                p.alias
            )
        };
        // Routes ignore case, so a slug that only changes case is the page itself.
        if slug
            .strip_prefix('/')
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_lowercase()
            != p.url.trim_end_matches('/').to_lowercase()
        {
            aliases.push((slug, i));
        }
    }
    let mut pending = Vec::new();
    for (old, i) in aliases {
        let p = &pages[i];
        let fail = |why: &str| format!("redirect {old} for {} {why}", p.path);
        let path = old
            .strip_prefix('/')
            .ok_or_else(|| fail("must start with /"))?;
        let path = path.strip_suffix('/').unwrap_or(path);
        let key = if old == "/" {
            String::new()
        } else {
            format!("{path}/")
        };
        if old != "/" && !valid(path) {
            return Err(fail("is not a valid path").into());
        }
        if key.to_lowercase().starts_with("assets/") {
            return Err(fail("uses the reserved assets folder").into());
        }
        if !routes.insert(key.to_lowercase()) {
            return Err(fail("conflicts with an existing route").into());
        }
        let base = if cfg.mount.is_empty() {
            prefix(&key)
        } else {
            cfg.mount.clone()
        };
        sources.aliases.insert(path.to_string(), p.path.clone());
        site.published.insert(format!("/{key}"));
        pending.push((key, esc(&format!("{base}{}", p.url)), i));
    }
    Ok(pending)
}

pub fn redirect_pages(
    cfg: &Config,
    pages: &[Page],
    pending: Vec<(String, String, usize)>,
    site: &mut Site,
) {
    for (key, href, i) in pending {
        let title = esc(&pages[i].title);
        site.files.insert(format!("{key}index.html"),format!(r#"<!doctype html><html lang="{}"><meta charset="utf-8"><meta name="robots" content="noindex"><meta http-equiv="refresh" content="0;url={href}"><title>{title}</title><a href="{href}">{title}</a></html>"#,cfg.lang).into_bytes());
    }
}

// Gregorian calendar. Feeds use midnight UTC for date-only posts.
fn rss_date(s: &str) -> Result<String> {
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 4 | 7) {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
    {
        return Err("expected date YYYY-MM-DD".into());
    }
    let y = s[..4].parse::<usize>()?;
    let m = s[5..7].parse::<usize>()?;
    let d = s[8..].parse::<usize>()?;
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let lengths = [
        31,
        28 + usize::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if y == 0 || !(1..=12).contains(&m) || d == 0 || d > lengths[m - 1] {
        return Err(format!("invalid blog date {s}").into());
    }
    let a = y - 1;
    let day = (a + a / 4 - a / 100 + a / 400 + lengths[..m - 1].iter().sum::<usize>() + d) % 7;
    let weekday = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][day];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][m - 1];
    Ok(format!("{weekday}, {d:02} {month} {y:04} 00:00:00 GMT"))
}

pub fn blog(
    cfg: &Config,
    pages: &mut Vec<Page>,
    sources: &mut Sources,
    routes: &mut BTreeSet<String>,
    site: &mut Site,
) -> Result<()> {
    if cfg.blog.is_empty() {
        return Ok(());
    }
    let root = format!("{}/", cfg.blog);
    if !routes.insert(root.to_lowercase()) || root.eq_ignore_ascii_case("assets/") {
        return Err("blog index route already in use or reserved".into());
    }
    let posts: Vec<_> = pages
        .iter()
        .filter(|p| p.path.starts_with(&root) && !p.unlisted)
        .collect();
    let body = feeds(cfg, site, &root, posts)?;
    let path = format!("{root}index.md");
    let mut page = Page::new(&path, &body)?.unwrap();
    page.generated = true;
    page.order = i64::MIN;
    pages.push(page);
    sources.pages.insert(path);
    Ok(())
}

// A governed collection can contain posts at any approved canonical route.
// Its root is an existing record. No extra landing page is authorised.
pub(crate) fn collection_feeds(cfg: &Config, pages: &[Page], site: &mut Site) -> Result<()> {
    let posts: Vec<_> = pages.iter().filter(|p| p.allows(Surface::Feed)).collect();
    if !posts.is_empty() {
        feeds(cfg, site, "", posts)?;
    }
    Ok(())
}

fn feeds(cfg: &Config, site: &mut Site, root: &str, mut posts: Vec<&Page>) -> Result<String> {
    posts.sort_by(|a, b| b.date.cmp(&a.date).then(a.path.cmp(&b.path)));
    let latest = &posts.first().ok_or("blog has no listed posts")?.date;
    let url = if root.is_empty() && !posts.iter().any(|p| p.url.is_empty()) {
        esc(&format!("{}{}", cfg.url, posts[0].url))
    } else {
        esc(&format!("{}{root}", cfg.url))
    };
    let atom_url = esc(&format!("{}{root}atom.xml", cfg.url));
    let name = esc(&cfg.name);
    let mut rss = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>{name}</title><link>{url}</link><description>{name} updates</description>"#
    );
    let mut atom = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><feed xmlns="http://www.w3.org/2005/Atom"><title>{name}</title><id>{url}</id><link href="{url}"/><link rel="self" href="{atom_url}"/><author><name>{name}</name></author><updated>{latest}T00:00:00Z</updated>"#
    );
    let mut body = String::from("# Blog\n\n");
    for p in posts {
        if p.title.trim().is_empty() {
            return Err(format!("{} requires a front matter title", p.path).into());
        }
        let date = &p.date;
        let pubdate = rss_date(date).map_err(|e| format!("{}: {e}", p.path))?;
        let title = esc(&p.title);
        let desc = esc(if p.description.is_empty() {
            &p.title
        } else {
            &p.description
        });
        let link = esc(&format!("{}{}", cfg.url, p.url));
        write!(rss,"<item><title>{title}</title><link>{link}</link><guid>{link}</guid><pubDate>{pubdate}</pubDate><description>{desc}</description></item>").unwrap();
        write!(atom,r#"<entry><title>{title}</title><id>{link}</id><link href="{link}"/><updated>{date}T00:00:00Z</updated><summary>{desc}</summary></entry>"#).unwrap();
        // Quote punctuation so a title cannot inject Markdown into the index.
        let label = p.title.chars().fold(String::new(), |mut s, c| {
            if c.is_ascii_punctuation() {
                s.push('\\')
            }
            s.push(c);
            s
        });
        writeln!(body, "- {date} [{label}](/{})", p.path).unwrap();
    }
    if !cfg.url.is_empty() {
        rss.push_str("</channel></rss>");
        atom.push_str("</feed>");
        site.files
            .insert(format!("{root}rss.xml"), rss.into_bytes());
        site.files
            .insert(format!("{root}atom.xml"), atom.into_bytes());
    }

    Ok(body)
}
