use crate::{
    Result,
    markdown::Page,
    publication::Surface,
    site::{Config, Site, route},
};
use std::fmt::Write;

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn icon(name: &str) -> String {
    let d = match name {
        "book" => "M12 6Q7 3 2 5v15q5-2 10 1 5-3 10-1V5q-5-2-10 1v15",
        "download" => "M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4",
        "zap" => "M14 2 4 14h7l-1 8 10-12h-7z",
        "folder" => {
            "M2 19V6a2 2 0 0 1 2-2h6l2 3h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2ZM2 10h20"
        }
        "pen" => "m14 6 4 4M4 16l-1 5 5-1L21 7a2 2 0 0 0 0-3l-1-1a2 2 0 0 0-3 0Z",
        "compass" => "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Zm-6-4-6 2-2 6 6-2Z",
        "image" => {
            "M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2Zm1 18L16 11l5 5M10 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0Z"
        }
        "diagram" => "M9 3h6v5H9zM3 16h6v5H3zM15 16h6v5h-6zM12 8v4M6 16v-4h12v4",
        "layers" => "m12 3 10 5-10 5L2 8zM2 12l10 5 10-5M2 16l10 5 10-5",
        "palette" => {
            "M13 2a10 10 0 1 0-1 20q3 0 2-3t3-4q6 0 5-5a10 10 0 0 0-9-8ZM7 9h.5M11 6h.5M16 7h.5M6 14h.5"
        }
        "code" => "m7 7-5 5 5 5m10-10 5 5-5 5m-3-14-4 18",
        "terminal" => "m4 5 7 7-7 7m9 0h7",
        "search" => "M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM16 16l5 5",
        "sliders" => "M3 7h4m4 0h10M3 17h10m4 0h4M7 5h4v4H7zM13 15h4v4h-4z",
        "cloud" => {
            "M7 18a5 5 0 1 1 .2-10 6.5 6.5 0 0 1 12.4 2A4 4 0 0 1 18 18h-2m-4 3V11m-3 3 3-3 3 3"
        }
        "list" => "M8 6h13M8 12h13M8 18h8M3 6h.1M3 12h.1M3 18h.1",
        "clock" => "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 6v6l4 2",
        "sun" => {
            "M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.4 1.4m11.2 11.2L19 19M5 19l1.4-1.4M17.6 6.4 19 5"
        }
        "moon" => "M20.8 14A9 9 0 0 1 10 3.2 9 9 0 1 0 20.8 14Z",
        "copy" => {
            "M10 8h9q2 0 2 2v9q0 2-2 2h-9q-2 0-2-2v-9q0-2 2-2ZM15 5q0-2-2-2H5q-2 0-2 2v8q0 2 2 2"
        }
        "link" => "m10 14 4-4m-3-3 2-2a4.25 4.25 0 1 1 6 6l-2 2m-4 4-2 2a4.25 4.25 0 1 1-6-6l2-2",
        "print" => "M6 8V3h12v5M6 17H3V8h18v9h-3M6 14h12v7H6zM17 11h1",
        "menu" => "M3 6h18M3 12h18M3 18h18",
        "close" => "M5 5l14 14M19 5 5 19",
        "right" => "M4 12h16m-6-6 6 6-6 6",
        "left" => "M20 12H4m6-6-6 6 6 6",
        "down" => "m6 9 6 6 6-6",
        "external" => "M6 18 18 6M7 6h11v11",
        _ => "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h5",
    };
    format!(r#"<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="{d}"/></svg>"#)
}

fn sidebar(pages: &[&Page], index: usize, base: &str, cfg: &Config) -> String {
    let mut html = String::new();
    let current = pages[index];
    let listed: Vec<_> = pages
        .iter()
        .copied()
        .filter(|p| p.allows(Surface::Navigation))
        .collect();
    let index = listed
        .iter()
        .position(|p| p.path == current.path)
        .unwrap_or(usize::MAX);
    let pages = listed.as_slice();
    let mut offset = 0;
    let mut stack: Vec<&str> = Vec::new();
    for group in pages.chunk_by(|a, b| a.group == b.group) {
        let active = (offset..offset + group.len()).contains(&index);
        let parts: Vec<_> = group[0].group.split(" / ").collect();
        let keep = stack.iter().zip(&parts).take_while(|(a, b)| a == b).count();
        html.push_str(&"</details>".repeat(stack.len() - keep));
        stack.truncate(keep);
        // A flat group shows its pages without a heading.
        let flat = parts.len() == 1
            && cfg
                .flat_groups
                .iter()
                .any(|g| g.to_lowercase() == parts[0].to_lowercase());
        let parts = if flat { &[][..] } else { &parts[..] };
        for part in parts.iter().skip(keep) {
            stack.push(part);
            let path = stack.join(" / ");
            let selected =
                current.group == path || current.group.starts_with(&format!("{path} / "));
            // Configured names ignore case, as they do for group order.
            let folded = || {
                cfg.collapsed_groups
                    .iter()
                    .any(|g| g.to_lowercase() == path.to_lowercase())
            };
            let opened = if selected || (pages.len() < 80 && !folded()) {
                " open"
            } else {
                ""
            };
            write!(
                html,
                r#"<details{opened}><summary>{}{}</summary>"#,
                esc(part),
                icon("down")
            )
            .unwrap();
        }
        // Bound navigation markup on large manuals. Each abbreviated group still
        // provides a static link, with previous/next access to every page.
        let from = if active {
            (index - offset).saturating_sub(35)
        } else {
            0
        };
        let cap = if active || pages.len() < 160 { 80 } else { 8 };
        let to = group.len().min(from + cap);
        let mut item = |i: usize, label: &str| {
            let page = group[i];
            let current = if offset + i == index {
                " aria-current=\"page\""
            } else {
                ""
            };
            write!(
                html,
                r#"<a href="{}"{current}>{}<span>{}</span></a>"#,
                cfg.link(base, &page.url),
                icon(&page.icon),
                esc(label)
            )
            .unwrap();
        };
        if from > 0 {
            item(0, "First page")
        }
        for (i, page) in group.iter().enumerate().take(to).skip(from) {
            item(i, &page.label)
        }
        if to < group.len() {
            item(to, "More pages…")
        }
        offset += group.len();
    }
    html.push_str(&"</details>".repeat(stack.len()));
    html
}

fn theme_styles(paths: &[String], base: &str) -> String {
    paths
        .iter()
        .map(|s| {
            format!(
                r#"<link rel="stylesheet" href="{base}assets/media/{}">"#,
                esc(s)
            )
        })
        .collect::<String>()
}

fn link_home(pages: &[impl std::borrow::Borrow<Page>]) -> bool {
    pages.iter().any(|p| {
        let page = p.borrow();
        page.grants.is_none() || (page.url.is_empty() && page.allows(Surface::Navigation))
    })
}

fn metadata(site: &mut Site, cfg: &Config, pages: &[Page]) {
    let base = if cfg.mount.is_empty() {
        "/"
    } else {
        &cfg.mount
    };
    let name = esc(&cfg.name);
    let styles = theme_styles(&cfg.styles, base);
    let lang = &cfg.lang;
    let mode = &cfg.theme;
    let home = if link_home(pages) {
        format!(r#"<a href="{}">Return to {name}</a>"#, cfg.link(base, ""))
    } else {
        String::new()
    };
    let missing = format!(
        r#"<!doctype html>
<html lang="{lang}" data-theme="{mode}"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex"><title>Page not found · {name}</title>
<script src="{base}assets/mode.js"></script>
<link rel="stylesheet" href="{base}assets/blodbok.css">{styles}
</head><body><main class="wrap"><div class="context"><span>{name} / 404</span></div>
<h1>Page not found</h1><article><p>This page may have moved.</p>
{home}</article></main></body></html>"#
    );
    site.files.insert("404.html".into(), missing.into_bytes());
    if !cfg.url.is_empty()
        && pages
            .iter()
            .any(|p| p.grants.is_none() || p.allows(Surface::Sitemap))
    {
        let mut xml = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
        );
        for p in pages.iter().filter(|p| p.allows(Surface::Sitemap)) {
            writeln!(xml, "  <url><loc>{}</loc></url>", esc(&cfg.address(&p.url))).unwrap();
        }
        xml.push_str("</urlset>\n");
        site.files.insert("sitemap.xml".into(), xml.into_bytes());
    }
}

pub fn output(site: &mut Site, cfg: &Config, pages: &[Page], live: Option<u64>) -> Result<()> {
    for (name, bytes) in [
        (
            "blodbok.css",
            include_bytes!("../web/blodbok.css").as_slice(),
        ),
        ("static.css", include_bytes!("../web/static.css")),
        ("blodbok.js", include_bytes!("../web/blodbok.js")),
        ("mode.js", include_bytes!("../web/mode.js")),
        ("inter.woff2", include_bytes!("../web/inter.woff2")),
        ("Inter-OFL.txt", include_bytes!("../web/Inter-OFL.txt")),
        ("mark.svg", include_bytes!("../web/mark.svg")),
    ] {
        site.files.insert(format!("assets/{name}"), bytes.to_vec());
    }
    metadata(site, cfg, pages);
    let mut index = Vec::new();
    let mut sections = vec![Vec::new(); cfg.tabs.len().max(1)];
    for p in pages {
        sections[cfg.section(&p.path).unwrap_or(0)].push(p);
        // Search adds the base to relative entries. Direct links start with /.
        let target = if cfg.direct() {
            cfg.link(&p.base, &p.url)
        } else {
            p.url.clone()
        };
        for s in p.sections.iter().filter(|_| p.allows(Surface::Search)) {
            let url = if s.id.is_empty() {
                target.clone()
            } else {
                format!("{target}#{}", s.id)
            };
            index.push((
                url,
                &p.title,
                &s.title,
                s.text.split_whitespace().collect::<Vec<_>>().join(" "),
                &p.group,
            ));
        }
    }
    let searchable = pages
        .iter()
        .any(|p| p.grants.is_none() || p.allows(Surface::Search));
    for section in &sections {
        for (i, p) in section.iter().enumerate() {
            let page = document(cfg, section, i, live, searchable);
            site.files
                .insert(format!("{}index.html", p.url), page.into_bytes());
        }
    }
    site.files
        .insert("assets/search.json".into(), serde_json::to_vec(&index)?);
    Ok(())
}

// Metadata that only makes sense at a known public address.
fn public_head(cfg: &Config, p: &Page) -> String {
    if cfg.url.is_empty() || p.unlisted {
        return String::new();
    }
    let url = esc(&cfg.address(&p.url));
    let mut out = format!(
        r#"<link rel="canonical" href="{url}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="{}">
<meta property="og:title" content="{}">
<meta property="og:url" content="{url}">
<meta name="twitter:card" content="summary">"#,
        esc(&cfg.name),
        esc(&p.title)
    );
    if !p.description.is_empty() {
        write!(
            out,
            "\n<meta property=\"og:description\" content=\"{}\">",
            esc(&p.description)
        )
        .unwrap();
    }
    if !cfg.blog.is_empty() {
        for (kind, file, label) in [("rss", "rss.xml", "RSS"), ("atom", "atom.xml", "Atom")] {
            write!(
                out,
                "\n<link rel=\"alternate\" type=\"application/{kind}+xml\" title=\"{} {label} feed\" href=\"{}{}/{file}\">",
                esc(&cfg.name),
                p.base,
                esc(&cfg.blog)
            )
            .unwrap();
        }
    }
    out
}

fn footer(cfg: &Config, base: &str) -> String {
    if cfg.footer_text.is_empty() && cfg.footer_links.is_empty() {
        return String::new();
    }
    let mut out = String::from(r#"<footer class="site-footer"><div class="wrap">"#);
    if !cfg.footer_text.is_empty() {
        write!(out, "<p>{}</p>", esc(&cfg.footer_text)).unwrap();
    }
    if !cfg.footer_links.is_empty() {
        out.push_str(r#"<nav aria-label="Footer">"#);
        for link in &cfg.footer_links {
            let href = if link.page.is_empty() {
                esc(&link.url)
            } else {
                esc(&cfg.link(base, &route(&link.page)))
            };
            write!(out, r#"<a href="{href}">{}</a>"#, esc(&link.label)).unwrap();
        }
        out.push_str("</nav>");
    }
    out.push_str("</div></footer>");
    out
}

fn document(
    cfg: &Config,
    pages: &[&Page],
    i: usize,
    live: Option<u64>,
    searchable: bool,
) -> String {
    let p = pages[i];
    let base = &p.base;
    let name = esc(&cfg.name);
    let title = esc(&p.title);
    let logo = if cfg.logo.is_empty() {
        "mark.svg".into()
    } else {
        format!("media/{}", esc(&cfg.logo))
    };
    let version = if cfg.version.is_empty() {
        String::new()
    } else {
        format!(r#"<span class="version">{}</span>"#, esc(&cfg.version))
    };
    let styles = theme_styles(&cfg.styles, base) + &theme_styles(&p.styles, base);
    let mark = format!(r#"<img src="{base}assets/{logo}" width="36" height="32" alt="">{name}"#);
    let brand = if link_home(pages) {
        format!(
            r#"<a class="brand" href="{}">{mark}</a>{version}"#,
            cfg.link(base, "")
        )
    } else {
        format!(r#"<span class="brand">{mark}</span>{version}"#)
    };
    let mut tabs = String::new();
    let which = cfg
        .section(&p.path)
        .or_else(|| cfg.tabs.iter().position(|t| t.page == p.path))
        .unwrap_or(0);
    for (n, t) in cfg.tabs.iter().enumerate() {
        let sel = if which == n {
            " class=\"selected\""
        } else {
            ""
        };
        write!(
            tabs,
            r#"<a{sel} href="{}">{}</a>"#,
            cfg.link(base, &route(&t.page)),
            esc(&t.label)
        )
        .unwrap()
    }
    let repo = if cfg.repo.is_empty() {
        String::new()
    } else {
        format!(
            r#"<a class="repo" href="{}">Repository{}</a>"#,
            esc(&cfg.repo),
            icon("external")
        )
    };
    let mut toc = String::new();
    for s in &p.sections {
        let text = if s.level == 0 { "Overview" } else { &s.title };
        let id = if s.level == 0 { &p.title_id } else { &s.id };
        write!(
            toc,
            r##"<a href="#{}" class="level{}">{}</a>"##,
            esc(id),
            s.level,
            esc(text)
        )
        .unwrap();
    }
    let mut pager = String::new();
    for (n, rel, arrow, label) in [
        (
            (0..i).rev().find(|&n| pages[n].allows(Surface::Pager)),
            "prev",
            "left",
            "Previous",
        ),
        (
            (i + 1..pages.len()).find(|&n| pages[n].allows(Surface::Pager)),
            "next",
            "right",
            "Next",
        ),
    ] {
        if let Some(pg) = n.and_then(|v| pages.get(v)) {
            write!(
                pager,
                r#"<a rel="{rel}" href="{}">{}<span><small>{label}</small>{}</span></a>"#,
                cfg.link(base, &pg.url),
                icon(arrow),
                esc(&pg.label)
            )
            .unwrap();
        }
    }
    let embedded = p.allows(Surface::EmbeddedSource);
    format!(
        include_str!("../web/page.html"),
        version_switch = p.version_switch,
        lang = cfg.lang,
        head = public_head(cfg, p),
        footer = footer(cfg, base),
        robots = if p.unlisted {
            r#"<meta name="robots" content="noindex">"#
        } else {
            ""
        },
        name = name,
        title = title,
        base = base,
        logo = logo,
        brand = brand,
        styles = styles,
        tabs = tabs,
        repo = repo,
        mode = cfg.theme,
        description = esc(&p.description),
        side = sidebar(pages, i, base, cfg),
        logout = if cfg.logout.is_empty() {
            String::new()
        } else {
            format!(
                r#"<form method="post" action="{}"><button type="submit">Sign out</button></form>"#,
                esc(&cfg.logout)
            )
        },
        toc = toc,
        group = esc(&p.group),
        title_id = esc(&p.title_id),
        body = if cfg.edit_url.is_empty() || p.generated || !p.allows(Surface::Edit) {
            p.html.clone()
        } else {
            format!(
                r#"{}<p class="edit-page"><a href="{}{}">Edit this page on GitHub</a></p>"#,
                p.html,
                esc(&cfg.edit_url),
                esc(&p.path)
            )
        },
        find = if searchable {
            format!(
                r#"<button class="find" aria-label="Search docs">{search}<span>Search docs…</span><kbd>Ctrl K</kbd></button>"#,
                search = icon("search")
            )
        } else {
            String::new()
        },
        copy = if embedded {
            format!(
                r#"<button id="bb-copy-page" title="Copy as Markdown">{copy}Copy page</button>"#,
                copy = icon("copy")
            )
        } else {
            String::new()
        },
        view = if embedded {
            format!(
                r#"<button class="source-view">{code}View Markdown</button>"#,
                code = icon("code")
            )
        } else {
            String::new()
        },
        source = if embedded {
            format!(
                r#"<dialog id="bb-source" aria-label="Page Markdown">
  <div class="dialog-title">{code}Markdown<button class="dismiss" aria-label="Close Markdown">{close}</button></div>
  <pre>{source}</pre>
</dialog>"#,
                code = icon("code"),
                close = icon("close"),
                source = esc(&p.body)
            )
        } else {
            String::new()
        },
        pager = pager,
        menu = icon("menu"),
        search = icon("search"),
        sun = icon("sun"),
        moon = icon("moon"),
        list = icon("list"),
        link = icon("link"),
        close = icon("close"),
        print = icon("print"),
        live = live
            .map(|n| format!(r#" data-live="{n}""#))
            .unwrap_or_default()
    )
}
