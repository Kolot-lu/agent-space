//! Line-oriented splitter from a rules file into atomic candidates.

use super::front::read_front_matter;
use super::scan::{
    atx_heading, fence_close, fence_open, is_indented, is_paragraph_line, item_continues,
    leading_spaces, looks_like_block_break, sibling_item, skip_noise, top_level_marker,
};
use super::text::{
    IMPORT_MAX_CANDIDATES, enough_words, heading_slug, make_body, make_title, record_fields_ok,
};
use super::{ImportCandidate, RuleFileFormat};

/// Splits `text` into validated candidates, capped at 200.
pub(super) fn split_rules(format: RuleFileFormat, text: &str) -> Vec<ImportCandidate> {
    let front = read_front_matter(format, text);
    let lines: Vec<&str> = front.body.lines().collect();
    let mut index = 0;
    let mut tag: Option<String> = None;
    let mut out = Vec::new();
    while index < lines.len() && out.len() < IMPORT_MAX_CANDIDATES {
        index = skip_noise(&lines, index);
        if index >= lines.len() {
            break;
        }
        if let Some(heading) = atx_heading(lines[index]) {
            if (2..=4).contains(&heading.0) {
                tag = heading_slug(heading.1);
            }
            index += 1;
            continue;
        }
        if let Some(marker_len) = top_level_marker(lines[index]) {
            let start = index;
            let (item, next) = take_item(&lines, index, marker_len, leading_spaces(lines[index]));
            index = next;
            push_candidate(
                &mut out,
                &item,
                start,
                front.body_start_line,
                &front,
                tag.as_deref(),
            );
            continue;
        }
        if is_paragraph_line(lines[index]) {
            let start = index;
            let (item, next) = take_paragraph(&lines, index);
            index = next;
            push_candidate(
                &mut out,
                &item,
                start,
                front.body_start_line,
                &front,
                tag.as_deref(),
            );
            continue;
        }
        index += 1;
    }
    out
}

fn push_candidate(
    out: &mut Vec<ImportCandidate>,
    item: &str,
    start: usize,
    body_start_line: u32,
    front: &super::front::FrontMatter,
    tag: Option<&str>,
) {
    if out.len() >= IMPORT_MAX_CANDIDATES || !enough_words(item) {
        return;
    }
    let title = make_title(item);
    let mut body = make_body(item);
    if !front.applies_to.is_empty() {
        body.push_str("\n\nApplies to: ");
        body.push_str(&front.applies_to.join(", "));
        body = make_body(&body);
    }
    let tags = tag.map_or_else(Vec::new, |slug| vec![slug.to_owned()]);
    if title.is_empty() || !record_fields_ok(&title, &body, &tags) {
        return;
    }
    let line = body_start_line.saturating_add(u32::try_from(start).unwrap_or(u32::MAX));
    out.push(ImportCandidate {
        title,
        body,
        scope: front.scope.clone(),
        tags,
        line,
    });
}

fn take_item(
    lines: &[&str],
    start: usize,
    marker_len: usize,
    parent_indent: usize,
) -> (String, usize) {
    let first = lines[start].get(marker_len..).unwrap_or("").to_owned();
    let mut parts = vec![first];
    let mut index = start + 1;
    let mut fence: Option<&str> = None;
    while index < lines.len() {
        let line = lines[index];
        if let Some(open) = fence {
            parts.push(line.to_owned());
            if fence_close(line, open) {
                fence = None;
            }
            index += 1;
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            parts.push(line.to_owned());
            index += 1;
            continue;
        }
        if line.trim().is_empty() {
            if item_continues(lines, index + 1) {
                parts.push(String::new());
                index += 1;
                continue;
            }
            break;
        }
        if sibling_item(line, parent_indent) || atx_heading(line).is_some() {
            break;
        }
        if !is_indented(line) && looks_like_block_break(line) {
            break;
        }
        parts.push(line.trim_end().to_owned());
        index += 1;
    }
    (parts.join("\n"), index)
}

fn take_paragraph(lines: &[&str], start: usize) -> (String, usize) {
    let mut parts = vec![lines[start].trim().to_owned()];
    let mut index = start + 1;
    while index < lines.len() && is_paragraph_line(lines[index]) {
        parts.push(lines[index].trim().to_owned());
        index += 1;
    }
    (parts.join("\n"), index)
}
