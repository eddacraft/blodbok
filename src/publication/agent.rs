//! Build the agent surface from the same in-memory decisions as HTML.
use super::{Manifest, Surface, agent_guard::Reference};
use crate::{
    Result,
    markdown::{self, Location, Page},
    site::{Site, Sources},
};
use pulldown_cmark::{Event, HeadingLevel, LinkType, Parser, Tag, TagEnd};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn emit(
    manifest: &Manifest,
    pages: &mut [Page],
    sources: &Sources,
    site: &mut Site,
) -> Result<()> {
    let routes: BTreeSet<_> = manifest
        .records
        .values()
        .filter(|d| d.grants[&Surface::Agent])
        .map(|d| d.route.as_str())
        .collect();
    let selected: BTreeMap<_, _> = pages
        .iter()
        .filter(|p| p.allows(Surface::Agent))
        .map(|p| (format!("{}{}", p.base, p.url), p))
        .collect();
    if !selected
        .keys()
        .map(String::as_str)
        .eq(routes.iter().copied())
    {
        return Err("E_POLICY".into());
    }
    if selected.is_empty() {
        return Ok(());
    }
    let mut index = String::from("# Documentation\n\n");
    let mut full = String::new();
    let mut index_links = Vec::new();
    let mut full_links = Vec::new();
    for (number, (route, &page)) in selected.iter().enumerate() {
        if page.ambiguous_id {
            return Err("E_LINK".into());
        }
        let mut links = vec![Reference::Url(route.clone())];
        let body = body(page, sources, manifest, &selected, number, &mut links)?;
        // A reference definition can precede the first visible heading.
        // Resolve all such definitions before removing a repeated title.
        let body = without_plain_title(&body, &page.title);
        let title = escape_title(&page.title);
        index_links.push(Reference::Url(format!("{route}index.md")));
        index.push_str(&format!("- [{title}]({route}index.md)\n"));
        let mut section = format!("# {title}\n\n[Canonical]({route})\n\n{body}");
        if !section.ends_with('\n') {
            section.push('\n');
        }
        if !full.is_empty() {
            full.push_str("\n---\n\n");
        }
        full.push_str(&section);
        insert(site, format!("{}index.md", page.url), section, &links)?;
        full_links.extend(links);
    }
    insert(site, "llms.txt".into(), index, &index_links)?;
    insert(site, "llms-full.txt".into(), full, &full_links)
}

fn escape_title(title: &str) -> String {
    let mut out = String::new();
    let mut chars = title.chars().peekable();
    let mut word = false;
    while let Some(c) = chars.next() {
        let internal = c == '_' && word && chars.peek().is_some_and(|c| c.is_alphanumeric());
        if c.is_ascii_punctuation() && !internal && !matches!(c, '.' | '-' | '/' | ':') {
            out.push('\\');
        }
        out.push(if c.is_control() { ' ' } else { c });
        word = c.is_alphanumeric();
    }
    out
}

fn insert(site: &mut Site, path: String, text: String, expected: &[Reference]) -> Result<()> {
    // Reparse each finished file. Joining pages must neither introduce
    // destinations nor hide them inside a preceding literal block.
    if super::agent_guard::check(&text, markdown::options())? != expected {
        return Err("E_LINK".into());
    }
    if site.files.insert(path, text.into_bytes()).is_some() {
        return Err("E_ROUTE".into());
    }
    Ok(())
}

// HTML takes the title from a leading H1. Avoid printing it twice, but keep
// any rich heading whose links, images or code would otherwise be lost.
fn without_plain_title<'a>(source: &'a str, title: &str) -> &'a str {
    let mut events = Parser::new_ext(source, markdown::options()).into_offset_iter();
    if let Some((
        Event::Start(Tag::Heading {
            level: HeadingLevel::H1,
            ..
        }),
        span,
    )) = events.next()
        && matches!(events.next(), Some((Event::Text(text), _)) if text.as_ref() == title)
        && matches!(events.next(), Some((Event::End(TagEnd::Heading(_)), _)))
    {
        return source[span.end..].trim_start_matches('\n');
    }
    source
}

fn body(
    page: &Page,
    sources: &Sources,
    manifest: &Manifest,
    selected: &BTreeMap<String, &Page>,
    number: usize,
    links: &mut Vec<Reference>,
) -> Result<String> {
    // Resolve against the same page path without changing reachability or
    // borrowing destinations from another page's approved assets.
    let mut origin = Page {
        path: page.path.clone(),
        base: page.base.clone(),
        url: page.url.clone(),
        grants: page.grants.clone(),
        ..Page::default()
    };
    let expanded = markdown::admonitions(&page.body).map_err(|_| "E_LINK")?;
    let source = expanded.as_ref();
    let parser = Parser::new_ext(source, markdown::options());
    // Inline the resolved reference links and remove their definitions.
    // Different pages may assign the same label to different resources.
    let mut edits: Vec<_> = parser
        .reference_definitions()
        .iter()
        .map(|(_, def)| (def.span.clone(), String::new()))
        .collect();
    let mut previous = 0;
    let mut pending = Vec::new();
    for (event, span) in parser.into_offset_iter() {
        match &event {
            Event::FootnoteReference(label) | Event::Start(Tag::FootnoteDefinition(label)) => {
                // The aggregate has one footnote namespace. Prefix only
                // parsed markers, leaving code and unbound literals alone.
                if !source[span.clone()].starts_with("[^") {
                    return Err("E_LINK".into());
                }
                let prefix = format!("p{number}-");
                let name = format!("{prefix}{label}");
                links.push(if matches!(event, Event::FootnoteReference(_)) {
                    Reference::Note(name)
                } else {
                    Reference::Definition(name)
                });
                edits.push((span.start + 2..span.start + 2, prefix));
            }
            Event::Start(
                Tag::Link {
                    dest_url,
                    title,
                    link_type,
                    ..
                }
                | Tag::Image {
                    dest_url,
                    title,
                    link_type,
                    ..
                },
            ) => {
                let image = matches!(event, Event::Start(Tag::Image { .. }));
                let mut target =
                    markdown::resolve(&mut origin, sources, dest_url, image, Location::Article)
                        .map_err(|_| "E_LINK")?;
                if target.starts_with(['#', '?']) {
                    target = format!("{}{}{target}", page.base, page.url);
                }
                let path = target.split(['?', '#']).next().unwrap();
                if let Some(destination) = selected.get(path) {
                    // Reserved UI IDs avoid heading collisions, even when
                    // the associated controls are absent from this page.
                    if let Some((_, id)) = target.split_once('#')
                        && !id.is_empty()
                        && (!destination.ids.contains(id)
                            || (matches!(id, "bb-source" | "bb-copy-page")
                                && !destination.allows(Surface::EmbeddedSource)))
                    {
                        return Err("E_LINK".into());
                    }
                } else {
                    let id = path
                        .strip_prefix(&page.base)
                        .and_then(|p| p.strip_prefix("assets/media/"))
                        .ok_or("E_LINK")?;
                    if page.media.get(id) != Some(&true)
                        || !manifest.assets.get(id).is_some_and(|d| d.assets)
                    {
                        return Err("E_ASSET".into());
                    }
                }
                let url = target
                    .replace('&', "&amp;")
                    .replace('(', "\\(")
                    .replace(')', "\\)");
                links.push(Reference::Url(target));
                let caption = if title.is_empty() {
                    String::new()
                } else {
                    format!(
                        " \"{}\"",
                        title
                            .replace('&', "&amp;")
                            .replace('\\', "\\\\")
                            .replace('"', "\\\"")
                    )
                };
                pending.push((
                    format!("({url}{caption})"),
                    *link_type == LinkType::Collapsed,
                ));
                previous = span.start + 1 + usize::from(image);
                continue;
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                // The last child ends at the closing bracket, even when the
                // label itself contains an image, code or escaped brackets.
                if source.as_bytes().get(previous) != Some(&b']') {
                    return Err("E_LINK".into());
                }
                let (suffix, collapsed) = pending.pop().ok_or("E_LINK")?;
                // pulldown-cmark omits the trailing [] from collapsed spans.
                let end = span.end + if collapsed { 2 } else { 0 };
                edits.push((previous + 1..end, suffix));
                previous = end;
                continue;
            }
            _ => (),
        }
        previous = span.end;
    }
    edits.sort_by_key(|(span, _)| span.start);
    let mut output = String::with_capacity(source.len());
    let mut cursor = 0;
    for (span, replacement) in edits {
        output.push_str(source.get(cursor..span.start).ok_or("E_LINK")?);
        output.push_str(&replacement);
        cursor = span.end;
    }
    output.push_str(source.get(cursor..).ok_or("E_LINK")?);
    // Source classification has already normalized CRLF. Markdown also
    // accepts a bare CR as a line break, including before field names.
    if output.contains('\r') {
        output = output.replace('\r', "\n");
    }
    Ok(output)
}
