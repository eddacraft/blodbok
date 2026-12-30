//! Validate the final Markdown at the publication boundary. The original
//! source and its metadata are checked separately, before rendering.
use pulldown_cmark::{Event, Options, Parser, Tag};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reference {
    Url(String),
    Note(String),
    Definition(String),
}

pub(super) fn check(text: &str, options: Options) -> Result<Vec<Reference>, &'static str> {
    if text.contains('\r') || text.contains("<!--") || text.trim_start().starts_with("---\n") {
        return Err("E_METADATA");
    }
    let mut literals = Vec::new();
    let mut links = Vec::new();
    let mut definitions = BTreeSet::new();
    let mut rules = BTreeSet::new();
    let parser = Parser::new_ext(text, options);
    if parser.reference_definitions().iter().next().is_some() {
        return Err("E_LINK");
    }
    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                links.push(Reference::Url(dest_url.into_string()))
            }
            Event::FootnoteReference(label) => links.push(Reference::Note(label.into_string())),
            Event::Start(Tag::FootnoteDefinition(label)) => {
                if !definitions.insert(label.to_string()) {
                    return Err("E_LINK");
                }
                links.push(Reference::Definition(label.into_string()));
            }
            Event::Rule => {
                rules.insert(range.start);
            }
            Event::Html(_) | Event::InlineHtml(_) => return Err("E_METADATA"),
            Event::Start(Tag::CodeBlock(_)) | Event::Code(_) => literals.push(range),
            _ => (),
        }
    }
    for link in &links {
        if let Reference::Note(name) = link
            && !definitions.contains(name.as_str())
        {
            return Err("E_LINK");
        }
    }
    let mut spans = literals.into_iter().peekable();
    let mut offset = 0;
    let mut delimiter = None;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        let content = line.trim_start_matches(|c: char| c.is_whitespace() || c == '>');
        if content.is_empty() {
            continue;
        }
        let start = offset - content.len();
        while spans.peek().is_some_and(|span| span.end <= start) {
            spans.next();
        }
        if spans.peek().is_some_and(|span| span.contains(&start)) {
            delimiter = None;
            continue;
        }
        if let Some((key, _)) = content.split_once(':') {
            let key = key.trim_end();
            // With a blank line after a rule, an ordinary paragraph like
            // "Note: ..." needs a closing marker to qualify as a header.
            let header = delimiter.is_some_and(|end| {
                end == offset - line.len()
                    || text[offset..]
                        .lines()
                        .take_while(|row| !row.trim().is_empty())
                        .any(|row| row.trim() == "---")
            });
            if key.eq_ignore_ascii_case("internal")
                || key.eq_ignore_ascii_case("private")
                || (header
                    && key
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')))
            {
                return Err("E_METADATA");
            }
        }
        // A Setext heading underline is not a metadata delimiter.
        delimiter = (content.trim_end() == "---" && rules.contains(&start)).then_some(offset);
    }
    Ok(links)
}
