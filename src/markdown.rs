use crate::{
    Result,
    publication::{Grants, Surface},
    render::{esc, icon},
    site::{Sources, route},
};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Default)]
pub struct Page {
    pub grants: Option<Grants>,
    // Validate all destinations. Only retained references make an asset reachable.
    pub media: BTreeMap<String, bool>,
    pub diagrams: VecDeque<String>,
    pub styles: Vec<String>,
    pub path: String,
    pub generated: bool,
    pub date: String,
    pub alias: String,
    pub url: String,
    pub base: String,
    pub unlisted: bool,
    pub title: String,
    pub description: String,
    pub label: String,
    pub group: String,
    pub icon: String,
    pub order: i64,
    pub body: String,
    pub html: String,
    pub(crate) version_switch: String,
    pub title_id: String,
    pub headings: BTreeSet<String>,
    pub ids: BTreeSet<String>,
    pub ambiguous_id: bool,
    pub fragments: Vec<(String, String)>,
    pub sections: Vec<Section>,
}

#[derive(Default)]
pub struct Section {
    pub level: u8,
    pub id: String,
    pub title: String,
    pub text: String,
}

// Read only top-level scalar metadata. Docusaurus extensions stay inert.
pub(crate) fn frontmatter(text: &str) -> Result<(BTreeMap<&str, String>, &str)> {
    let mut meta = BTreeMap::new();
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---\n") else {
        return Ok((meta, text));
    };
    let mut current = "";
    let mut remaining = rest;
    for row in rest.split_inclusive('\n') {
        remaining = &remaining[row.len()..];
        let line = row.trim();
        if line == "---" {
            return Ok((meta, remaining.trim_start_matches('\n')));
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if row.starts_with(char::is_whitespace) {
            if let Some(value) = meta.get_mut(current) {
                if !value.is_empty() {
                    value.push(' ')
                }
                value.push_str(line);
            }
            continue;
        }
        let (key, val) = line
            .split_once(':')
            .ok_or_else(|| format!("invalid front matter: {line}"))?;
        current = key.trim();
        let val = val.trim();
        let value = if matches!(val, ">" | "|" | ">-" | "|-") {
            ""
        } else if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            &val[1..val.len() - 1]
        } else {
            val
        };
        if meta.insert(current, value.to_owned()).is_some() {
            return Err(format!("duplicate key: {current}").into());
        }
    }
    Err("unterminated front matter".into())
}

fn display(s: &str) -> String {
    let s = s.replace(['-', '_'], " ");
    let mut letters = s.chars();
    letters
        .next()
        .map(|c| c.to_uppercase().to_string() + letters.as_str())
        .unwrap_or_default()
}

#[derive(PartialEq)]
pub(crate) enum Visibility {
    Draft,
    Unlisted,
    Listed,
}

pub(crate) fn visibility(meta: &BTreeMap<&str, String>) -> Result<Visibility> {
    let flag = |key: &str| -> Result<bool> {
        let Some(value) = meta.get(key) else {
            return Ok(false);
        };
        let scalar = value
            .split_once('#')
            .map_or(value.as_str(), |(v, _)| v)
            .trim();
        match scalar.to_ascii_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(format!("expected true or false for {key}").into()),
        }
    };
    let draft = flag("draft")?;
    let hidden = flag("unlisted")?;
    let public_hidden = flag("public_unlisted")?;
    Ok(if draft {
        Visibility::Draft
    } else if hidden || public_hidden {
        Visibility::Unlisted
    } else {
        Visibility::Listed
    })
}

impl Page {
    pub(crate) fn allows(&self, surface: Surface) -> bool {
        self.grants.as_ref().map_or_else(
            || !self.unlisted || matches!(surface, Surface::Html | Surface::EmbeddedSource),
            |grants| grants[&surface],
        )
    }

    pub fn new(name: &str, text: &str) -> Result<Option<Self>> {
        let (meta, body) = frontmatter(text)?;
        Self::from_parts(name, &meta, body)
    }

    pub(crate) fn from_parts(
        name: &str,
        meta: &BTreeMap<&str, String>,
        body: &str,
    ) -> Result<Option<Self>> {
        let get = |key: &str| meta.get(key).cloned().unwrap_or_default();
        let visibility = visibility(meta)?;
        if visibility == Visibility::Draft {
            return Ok(None);
        }
        let group = meta.get("group").cloned().unwrap_or_else(|| {
            name.rsplit_once('/')
                .map_or("Documentation".into(), |(dir, _)| {
                    dir.split('/').map(display).collect::<Vec<_>>().join(" / ")
                })
        });
        let order = get("sidebar_position");
        Ok(Some(Self {
            path: name.into(),
            date: get("date"),
            alias: get("slug"),
            unlisted: visibility == Visibility::Unlisted,
            url: route(name),
            group,
            body: body.into(),
            title: get("title"),
            label: get("sidebar_label"),
            description: get("description"),
            icon: get("icon"),
            order: if order.is_empty() {
                i64::MAX
            } else {
                order
                    .parse()
                    .map_err(|_| "sidebar_position must be an integer")?
            },
            ..Self::default()
        }))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Location {
    LeadingTitle,
    Article,
}

pub(crate) fn resolve(
    p: &mut Page,
    src: &Sources,
    dest: &str,
    image: bool,
    location: Location,
) -> Result<String> {
    let dest = dest.trim();
    if dest.chars().any(|x| x.is_control() || x == '\\') || dest.starts_with("//") {
        return Err(format!("invalid URL {dest:?}").into());
    }
    if dest.starts_with("https://")
        || dest.starts_with("http://")
        || (!image && (dest.starts_with("mailto:") || dest.starts_with("tel:")))
    {
        if p.grants.is_some() {
            return Err("E_LINK".into());
        }
        return Ok(dest.into());
    }
    let cut = dest.find(['?', '#']).unwrap_or(dest.len());
    let (path, tail) = dest.split_at(cut);
    if path.contains(':') {
        return Err(format!("unsupported URL {dest}").into());
    }
    let mut parts: Vec<_> = p.path.split('/').collect();
    if path.starts_with('/') {
        parts.clear()
    } else if !path.is_empty() {
        parts.pop();
    }
    for part in path.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| format!("link leaves docs/: {dest}"))?;
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    let root = &p.base;
    if src.media.contains(&path) {
        if image && !crate::site::mime(&path).is_some_and(|m| m.starts_with("image/")) {
            return Err(format!("not an image: {dest}").into());
        }
        if p.grants.is_some() {
            let retained =
                matches!(location, Location::Article) || p.allows(Surface::EmbeddedSource);
            *p.media.entry(path.clone()).or_default() |= retained;
        }
        return Ok(format!("{root}assets/media/{path}{tail}"));
    }
    if image {
        return Err(format!("missing image: {dest}").into());
    }
    let index = if path.is_empty() {
        "index.md".into()
    } else {
        format!("{path}/index.md")
    };
    let target = [path.clone(), format!("{path}.md"), index]
        .into_iter()
        .find(|item| src.pages.contains(item) || item == &p.path)
        .or_else(|| src.aliases.get(&path).cloned())
        .ok_or_else(|| format!("broken link: {dest}"))?;
    let url = route(&target);
    if let Some((_, id)) = tail.split_once('#')
        && !id.is_empty()
    {
        p.fragments.push((url.clone(), id.into()));
    }
    if url == p.url && !tail.is_empty() {
        Ok(tail.into())
    } else {
        Ok(crate::site::page_link(root, &url, src.direct) + tail)
    }
}

fn slug(text: &str, ids: &mut BTreeSet<String>) -> String {
    let mut base = text
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_whitespace() {
                Some('-')
            } else if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else {
                None
            }
        })
        .collect::<String>();
    if base.is_empty() {
        base = "section".into()
    }
    let mut candidate = base.clone();
    let mut n = 0;
    while !ids.insert(candidate.clone()) {
        n += 1;
        candidate = format!("{base}-{n}")
    }
    candidate
}

fn plain(events: &[Event<'_>]) -> String {
    let mut s = String::new();
    for event in events {
        match event {
            Event::Text(t) | Event::Code(t) => s.push_str(t),
            Event::SoftBreak | Event::HardBreak => s.push(' '),
            _ => (),
        }
    }
    s
}

// pulldown-cmark can split a block comment over several Html events.
// Only inspect HTML tokens. A literal comment in a code sample is content.
fn without_comments(input: Parser<'_>) -> Vec<Event<'_>> {
    let mut events = Vec::new();
    let mut input = input;
    while let Some(event) = input.next() {
        match event {
            Event::Start(Tag::HtmlBlock) => {
                let mut block = String::new();
                for part in input.by_ref() {
                    match part {
                        Event::End(TagEnd::HtmlBlock) => break,
                        Event::Html(text) | Event::Text(text) => block.push_str(&text),
                        _ => (),
                    }
                }
                // Preserve other raw HTML as escaped text, including any text
                // following the closing delimiter on the same line.
                let mut remaining = block.as_str();
                while let Some(after) = remaining.trim_start().strip_prefix("<!--") {
                    let Some((_, rest)) = after.split_once("-->") else {
                        break;
                    };
                    remaining = rest;
                }
                if !remaining.trim().is_empty() {
                    events.push(Event::Html(remaining.to_owned().into()));
                }
            }
            Event::InlineHtml(ref html) if html.starts_with("<!--") && html.ends_with("-->") => (),
            _ => events.push(event),
        }
    }
    events
}

pub(crate) fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_FOOTNOTES
}

enum Directive<'a> {
    Close,
    Unknown(&'a str),
    TrailingText,
    UnclosedTitle,
    Open { alert: &'static str, title: &'a str },
}

// Titles can contain bracketed Markdown (e.g. links). A later bracket in
// prose or an attribute must not move the end of the title.
fn split_title(text: &str) -> Option<(&str, &str)> {
    // Include the opening bracket so even a leading run of backticks is
    // parsed as inline Markdown, never as a fenced block.
    let mut opaque = Parser::new_ext(text, options())
        .into_offset_iter()
        .filter_map(|(event, range)| {
            // Skip complete inline constructs, including quoted link titles.
            // A link starting at byte zero uses the directive's own brackets,
            // so its destination is unexpected trailing text.
            (range.start > 0
                && matches!(
                    event,
                    Event::Code(_)
                        | Event::InlineHtml(_)
                        | Event::Start(Tag::Link { .. } | Tag::Image { .. })
                ))
            .then_some(range)
        })
        .peekable();
    let mut depth = 0;
    let mut chars = text.char_indices().skip(1);
    while let Some((i, ch)) = chars.next() {
        while opaque.peek().is_some_and(|span| span.end <= i) {
            opaque.next();
        }
        if opaque.peek().is_some_and(|span| span.contains(&i)) {
            continue;
        }
        match ch {
            '\\' => {
                chars.next();
            }
            '[' => depth += 1,
            ']' if depth == 0 => return Some((&text[1..i], text[i + 1..].trim())),
            ']' => depth -= 1,
            _ => (),
        }
    }
    None
}

// Attributes are opaque to blodbok. Only one complete list is ignored,
// so "{.wide} trailing {text}" still reaches the reader.
fn attribute_list(tail: &str) -> bool {
    let Some(attrs) = tail.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return false;
    };
    let mut quote = None;
    let mut chars = attrs.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            }
            _ if quote == Some(ch) => quote = None,
            _ if quote.is_some() => (),
            '"' | '\'' => quote = Some(ch),
            '{' | '}' => return false,
            _ => (),
        }
    }
    quote.is_none()
}

fn directive(value: &str) -> Option<Directive<'_>> {
    if value.is_empty() {
        return Some(Directive::Close);
    }
    let inner = value.trim_start_matches(':');
    let (kind, rest) = inner.split_at(inner.find([' ', '\t', '[', '{']).unwrap_or(inner.len()));
    if kind.is_empty() {
        return None;
    }
    let alert = match kind {
        "note" => "NOTE",
        "tip" | "success" => "TIP",
        "warning" | "caution" => "WARNING",
        "danger" => "CAUTION",
        "info" | "important" => "IMPORTANT",
        _ => return Some(Directive::Unknown(kind)),
    };
    // Attribute-only openers have no title and stay plain Markdown.
    if rest.starts_with('{') {
        return None;
    }
    // Docusaurus 2 uses a space before a title. Bracket titles can
    // have a trailing attribute list, which does not affect rendering.
    let rest = rest.trim();
    let title = if rest.starts_with('[') {
        let Some((title, tail)) = split_title(rest) else {
            return Some(Directive::UnclosedTitle);
        };
        if !tail.is_empty() && !attribute_list(tail) {
            return Some(Directive::TrailingText);
        }
        title.trim()
    } else {
        rest
    };
    Some(Directive::Open { alert, title })
}

// Migration and rendering must agree on which lines are literal examples.
fn guidance_lines(body: &str) -> impl Iterator<Item = (&str, Option<Directive<'_>>)> {
    let mut literals = Parser::new_ext(body, options())
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock) | Event::Code(_)
            )
            .then_some(range)
        })
        .peekable();
    let mut offset = 0;
    body.split_inclusive('\n').map(move |line| {
        while literals.peek().is_some_and(|r| r.end <= offset) {
            literals.next();
        }
        let literal = literals.peek().is_some_and(|r| r.contains(&offset));
        offset += line.len();
        let guidance = if literal {
            None
        } else {
            line.trim_end().strip_prefix(":::").and_then(directive)
        };
        (line, guidance)
    })
}

pub(crate) fn warn_directives(name: &str, body: &str) {
    if body.contains(":::") {
        for (_, guidance) in guidance_lines(body) {
            match guidance {
                Some(Directive::Unknown(kind)) => {
                    eprintln!("{name}: unknown directive kind '{kind}'")
                }
                Some(Directive::TrailingText) => {
                    eprintln!("{name}: unexpected text after bracketed title")
                }
                _ => (),
            }
        }
    }
}

// GFM alerts keep links, lists, fences and headings in the normal parser.
pub(crate) fn admonitions(body: &str) -> Result<std::borrow::Cow<'_, str>> {
    if !body.contains(":::") {
        return Ok(body.into());
    }
    enum Block {
        Alert,
        Literal,
    }
    let mut out = String::new();
    let mut block = None;
    for (line, guidance) in guidance_lines(body) {
        match guidance {
            Some(Directive::Close) => {
                if let Some(Block::Alert) = block.take() {
                    out.push('\n');
                    continue;
                }
            }
            // A longer fence is the outer block of a nested pair.
            Some(Directive::Open { .. } | Directive::TrailingText | Directive::UnclosedTitle)
                if block.is_some() || line.starts_with("::::") =>
            {
                return Err("nested admonitions are unsupported".into());
            }
            Some(Directive::UnclosedTitle) => return Err("unclosed admonition title".into()),
            Some(Directive::Open { alert, title }) => {
                block = Some(Block::Alert);
                out.push_str(&format!("\n> [!{alert}]\n"));
                if !title.is_empty() {
                    out.push_str(&format!("> **{title}**\n>\n"))
                }
                continue;
            }
            Some(Directive::TrailingText) => block = Some(Block::Literal),
            _ => (),
        }
        if matches!(block, Some(Block::Alert)) {
            out.push_str("> ")
        }
        if matches!(
            guidance,
            Some(Directive::Unknown(_) | Directive::TrailingText)
        ) {
            // Keep even link-like syntax in a malformed opener visible as written.
            for ch in line.chars() {
                if ch.is_ascii_punctuation() {
                    out.push('\\');
                }
                out.push(ch);
            }
        } else {
            out.push_str(line);
        }
    }
    if block.is_some() {
        return Err("unclosed admonition".into());
    }
    Ok(out.into())
}

// Match mermaid-svg's unquoted comment marker, including inline comments.
// A diagram's init directive uses the same delimiters and may span lines.
fn mermaid_comment(code: &str) -> bool {
    let mut init = false;
    for line in code.lines() {
        let mut line = line.trim();
        if let Some(rest) = line.strip_prefix("%%{")
            && rest.trim_start().starts_with("init:")
        {
            init = true;
            line = rest;
        }
        if init && let Some(rest) = line.strip_suffix("}%%") {
            init = false;
            line = rest;
        }
        if line.split('"').step_by(2).any(|part| part.contains("%%")) {
            return true;
        }
    }
    init
}

// Take exactly the displayed bytes from a marked block. The mark is
// descriptive only. It has no effect on rendering or execution authority.
pub(crate) fn examples(source: &str) -> Result<Vec<String>> {
    let normal = source.replace("\r\n", "\n");
    let (_, body) = frontmatter(&normal)?;
    let expanded = admonitions(body)?;
    let input = without_comments(Parser::new_ext(&expanded, options()));
    let mut examples = Vec::new();
    for (i, event) in input.iter().enumerate() {
        if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) = event
            && info.as_ref() == "sh verify"
        {
            examples.push(code_text(&input[i + 1..])?.1);
        }
    }
    Ok(examples)
}

fn code_text(events: &[Event<'_>]) -> Result<(usize, String)> {
    let end = events
        .iter()
        .position(|e| matches!(e, Event::End(TagEnd::CodeBlock)))
        .ok_or("code fence not closed")?;
    let mut code = plain(&events[..end]);
    if code.ends_with('\n') {
        code.pop();
    }
    Ok((end, code))
}

pub fn parse(p: &mut Page, src: &mut Sources) -> Result<()> {
    let body = std::mem::take(&mut p.body);
    let expanded = admonitions(&body)?;
    let input = without_comments(Parser::new_ext(&expanded, options()));
    let mut out = Vec::with_capacity(input.len());
    p.sections.push(Section::default());
    p.ids.extend(
        [
            "bb-content",
            "bb-nav",
            "bb-search",
            "bb-zoom",
            "bb-source",
            "bb-top",
            "bb-results",
            "bb-query",
            "bb-copy-page",
            "bb-toast",
        ]
        .map(String::from),
    );
    let mut i = 0;
    while i < input.len() {
        let mut event = input[i].clone();
        match &mut event {
            Event::Start(Tag::Heading { level, id, .. }) => {
                let end = i
                    + 1
                    + input[i + 1..]
                        .iter()
                        .position(|e| matches!(e, Event::End(TagEnd::Heading(_))))
                        .ok_or("heading not closed")?;
                let text = plain(&input[i + 1..end]);
                let anchor = slug(&text, &mut p.ids);
                p.headings.insert(anchor.clone());
                if i == 0 && *level == HeadingLevel::H1 {
                    for inline in &input[i + 1..end] {
                        match inline {
                            Event::Start(Tag::Image { dest_url, .. }) => {
                                resolve(p, src, dest_url, true, Location::LeadingTitle)?;
                            }
                            Event::Start(Tag::Link {
                                dest_url,
                                link_type,
                                ..
                            }) if p.grants.is_some()
                                || *link_type != pulldown_cmark::LinkType::Email =>
                            {
                                resolve(p, src, dest_url, false, Location::LeadingTitle)?;
                            }
                            _ => (),
                        }
                    }
                    if p.title.is_empty() {
                        p.title = text
                    }
                    p.title_id = anchor;
                    i = end + 1;
                    continue;
                }
                *id = Some(anchor.clone().into());
                if *level <= HeadingLevel::H3 {
                    p.sections.push(Section {
                        title: text,
                        level: *level as u8,
                        id: anchor,
                        ..Section::default()
                    });
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                *dest_url = resolve(p, src, dest_url, true, Location::Article)?.into();
            }
            Event::Start(Tag::Link {
                dest_url,
                link_type,
                ..
            }) => {
                if p.grants.is_some() || *link_type != pulldown_cmark::LinkType::Email {
                    *dest_url = resolve(p, src, dest_url, false, Location::Article)?.into();
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match &*kind {
                    CodeBlockKind::Fenced(s) => s.split_whitespace().next().unwrap_or(""),
                    _ => "",
                };
                let (offset, text) = code_text(&input[i + 1..])?;
                let end = i + 1 + offset;
                let code = text.as_str();
                if lang == "mermaid" && p.grants.is_some() && mermaid_comment(code) {
                    return Err("E_METADATA".into());
                }
                let mut block = code_box(code, lang);
                if let CodeBlockKind::Fenced(info) = &*kind
                    && let Some((_, name)) = info.split_once(" tab=")
                {
                    let label = name.trim().trim_matches('"');
                    if label.is_empty() || lang == "mermaid" {
                        return Err("expected a named code tab".into());
                    }
                    block = format!(
                        r#"<div class="code-choice" data-tab="{}">{block}</div>"#,
                        esc(label)
                    );
                }
                if lang == "mermaid" {
                    let n = src.diagrams.len();
                    let file = if p.grants.is_some() {
                        let name = p.diagrams.pop_front().ok_or("E_ASSET")?;
                        let output = src
                            .diagrams
                            .entry(code.into())
                            .or_insert_with(|| name.clone());
                        if *output != name {
                            return Err("E_ASSET".into());
                        }
                        output
                    } else {
                        src.diagrams
                            .entry(code.into())
                            .or_insert_with(|| format!("assets/diagram-{n}.svg"))
                    };
                    let root = &p.base;
                    let alt = esc(&format!(
                        "Diagram — {}",
                        code.lines().skip(1).take(3).collect::<Vec<_>>().join(" ")
                    ));
                    block = format!(
                        r#"<figure class="diagram"><img src="{root}{file}" alt="{alt}"><details><summary>Mermaid source</summary>{block}</details></figure>"#
                    );
                }
                p.sections
                    .last_mut()
                    .unwrap()
                    .text
                    .push_str(&format!(" {code} "));
                i = end;
                event = Event::Html(block.into())
            }
            Event::Html(s) | Event::InlineHtml(s) => event = Event::Text(s.clone()),
            Event::Text(s) | Event::Code(s) => {
                let t = &mut p.sections.last_mut().unwrap().text;
                t.push_str(s);
                t.push(' ');
            }
            Event::Start(Tag::FootnoteDefinition(id)) => {
                // Unlike heading slugs, explicit footnotes can reuse an
                // earlier heading or UI ID. Retain this for export checks.
                p.ambiguous_id |= !p.ids.insert(id.to_string());
            }
            _ => (),
        }
        out.push(event);
        i += 1;
    }
    if p.title.is_empty() {
        p.title = display(
            p.url
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default(),
        );
        if p.title.is_empty() {
            p.title = "Home".into()
        }
    }
    if p.title_id.is_empty() {
        p.title_id = slug(&p.title, &mut p.ids);
        p.headings.insert(p.title_id.clone());
    }
    if p.label.is_empty() {
        p.label = p.title.clone()
    }
    html::push_html(&mut p.html, out.into_iter());
    p.body = body;
    Ok(())
}

fn code_box(code: &str, lang: &str) -> String {
    let shell = matches!(lang, "shell" | "bash" | "sh" | "zsh" | "console");
    let label = if shell {
        "Terminal".into()
    } else if lang.is_empty() {
        "Code".into()
    } else {
        esc(lang)
    };
    let copy = icon("copy");
    let kind = if shell {
        icon("terminal")
    } else {
        icon("code")
    };
    let body = code
        .split('\n')
        .map(|line| {
            let line = highlight(line, lang);
            if shell && !line.is_empty() {
                format!(r#"<span class="command">{line}</span>"#)
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"<div class="codebox"><div class="codebar">{kind}{label}<button type="button" class="copy-code" aria-label="Copy code" title="Copy code">{copy}</button></div><pre><code>{body}</code></pre></div>"#
    )
}

// A deliberately small lexical highlighter. Never interpret highlighted text as HTML.
fn highlight(line: &str, lang: &str) -> String {
    if !matches!(
        lang,
        "sh" | "bash"
            | "zsh"
            | "shell"
            | "console"
            | "js"
            | "ts"
            | "javascript"
            | "typescript"
            | "rs"
            | "rust"
            | "py"
            | "python"
            | "json"
            | "css"
            | "toml"
            | "yaml"
            | "yml"
            | "go"
            | "ps1"
            | "powershell"
            | "c"
            | "cpp"
            | "cs"
            | "java"
            | "tsx"
            | "jsx"
            | "sql"
    ) {
        return esc(line);
    }
    let mut out = String::new();
    let mut s = line;
    while let Some(ch) = s.chars().next() {
        let comment = match lang {
            "js" | "ts" | "javascript" | "typescript" | "rs" | "rust" | "go" | "cpp" | "c"
            | "cs" | "java" | "jsx" | "tsx" => s.starts_with("//"),
            "py" | "python" | "toml" | "powershell" | "ps1" => ch == '#',
            "sh" | "bash" | "zsh" | "shell" | "console" | "yaml" | "yml" => {
                ch == '#'
                    && (s.len() == line.len()
                        || line[..line.len() - s.len()].ends_with(char::is_whitespace))
            }
            "sql" => s.starts_with("--"),
            _ => false,
        };
        let (n, colour) = if comment {
            (s.len(), "comment")
        } else if matches!(ch, '\'' | '"' | '`') {
            let mut escaped = false;
            let mut end = s.len();
            for (idx, c) in s.char_indices().skip(1) {
                if !escaped && c == ch {
                    end = idx + ch.len_utf8();
                    break;
                }
                escaped = !escaped && c == '\\';
            }
            (end, "str")
        } else if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            let n = s
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .unwrap_or(s.len());
            let w = &s[..n];
            (
                n,
                if (lang == "sql"
                    && [
                        "select", "from", "where", "insert", "update", "delete", "join", "into",
                        "as", "on", "order", "by", "limit",
                    ]
                    .iter()
                    .any(|k| w.eq_ignore_ascii_case(k)))
                    || w.starts_with("--")
                    || matches!(
                        w,
                        "let"
                            | "if"
                            | "else"
                            | "pub"
                            | "fn"
                            | "use"
                            | "return"
                            | "import"
                            | "from"
                            | "const"
                            | "true"
                            | "false"
                            | "def"
                            | "var"
                            | "export"
                            | "struct"
                            | "mut"
                            | "match"
                            | "impl"
                            | "enum"
                            | "async"
                            | "await"
                            | "class"
                            | "function"
                            | "for"
                            | "in"
                            | "while"
                            | "type"
                            | "interface"
                            | "null"
                            | "new"
                            | "public"
                            | "static"
                    )
                {
                    "key"
                } else if ch.is_ascii_digit() {
                    "number"
                } else if s[n..].starts_with('(')
                    || matches!(
                        w,
                        "blodbok" | "aps" | "curl" | "cargo" | "git" | "npm" | "Invoke-WebRequest"
                    )
                    || (matches!(lang, "yaml" | "yml" | "toml")
                        && !s[n..].starts_with("://")
                        && s[n..].trim_start().starts_with([':', '=']))
                {
                    "func"
                } else {
                    ""
                },
            )
        } else {
            (ch.len_utf8(), "")
        };
        let token = esc(&s[..n]);
        if colour.is_empty() {
            out.push_str(&token)
        } else {
            out.push_str(&format!(r#"<span class="{colour}">{token}</span>"#))
        }
        s = &s[n..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_specific_comments() {
        for lang in ["sh", "bash", "console", "yaml", "yml"] {
            let url = "https://example.com/install.sh#usage";
            assert_eq!(highlight(url, lang), url);
            assert!(
                highlight("cmd # help", lang).ends_with(r#"<span class="comment"># help</span>"#)
            );
        }
        for lang in ["rs", "rust", "js", "ts", "go"] {
            let result = highlight("#private // yes", lang);
            assert_eq!(result, r#"#private <span class="comment">// yes</span>"#);
            assert!(!highlight("#[derive(Debug)]", lang).contains("comment"));
        }
        assert!(!highlight("4 // 2", "py").contains("comment"));
        assert!(!highlight(r#"const address = "https://example.org";"#, "js").contains("comment"));
        assert!(highlight("x = 3 # why", "python").contains("comment"));
        assert!(!highlight("color: #fff", "css").contains("comment"));
    }

    #[test]
    fn comments_are_invisible_but_code_and_escaped_html_survive() {
        let source = "<!-- lint -->\n<!-- heading\nhint -->\n\n# Article\n\nBefore <!-- editorial-marker -->after\n\n```html\n<!-- example -->\n```\n\n<b>escaped</b>\n";
        let mut p = Page::new("file.md", source).unwrap().unwrap();
        parse(&mut p, &mut Sources::default()).unwrap();
        assert_eq!(p.title, "Article");
        assert_eq!(p.title_id, "article");
        for token in ["editorial-marker", "lint", "hint", "<h1"] {
            assert!(!p.html.contains(token), "{}", p.html);
        }
        assert!(p.html.contains("&lt;!-- example --&gt;"));
        assert!(p.html.contains("&lt;b&gt;escaped"));
        assert_eq!(p.body, source);
    }

    #[test]
    fn metadata_and_drafts() {
        let (meta, body) =
            frontmatter("\u{feff}---\ntitle: 'API'\ndescription: >-\n  First\n  line\n---\n# X")
                .unwrap();
        assert_eq!(meta["description"], "First line");
        assert_eq!(body, "# X");
        assert!(frontmatter("---\ntitle: A\ntitle: B\n---\n").is_err());
        assert!(
            Page::new("a.md", "---\ndraft: true # skip\n---\n")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn fragment_ids_are_unique() {
        let mut ids = BTreeSet::new();
        for expected in ["über-1", "über-1-1"] {
            assert_eq!(slug("Über 1!", &mut ids), expected);
        }
        assert_eq!(slug("?!", &mut ids), "section");
    }

    #[test]
    fn resolve_index_and_media_under_mount() {
        let mut p = Page::new("guides/setup.md", "").unwrap().unwrap();
        p.base = "/manual/".into();
        let mut src = Sources::default();
        src.pages.insert("api/index.md".into());
        src.media.insert("image.svg".into());
        assert_eq!(
            resolve(&mut p, &src, "../api/#tools", false, Location::Article).unwrap(),
            "/manual/api/#tools"
        );
        assert_eq!(
            resolve(&mut p, &src, "/image.svg", true, Location::Article).unwrap(),
            "/manual/assets/media/image.svg"
        );
        assert!(resolve(&mut p, &src, "../api/", true, Location::Article).is_err());
    }
}
