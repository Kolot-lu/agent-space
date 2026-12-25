//! Section splitter: one candidate per heading section, or one per heading-less file.

use super::front::{FrontMatter, read_front_matter};
use super::lines::{is_checklist, is_lead_in, is_link_only, text_words};
use super::scan::{atx_heading, fence_close, fence_open, html_comment_start, is_include_line};
use super::text::{
    IMPORT_MAX_CANDIDATES, IMPORT_MIN_WORDS, clean_heading, clip_section, file_title, make_body,
    make_title, record_fields_ok, source_line,
};
use super::{ImportCandidate, RuleFileFormat};

struct Heading {
    index: usize,
    level: usize,
    text: String,
}

/// Lines `start..end` of the body under `heading` (`None`: text before the first section).
struct Section<'a> {
    heading: Option<&'a str>,
    start: usize,
    end: usize,
}

/// Splits `text` into section candidates, capped at 200. `source` is appended as a reference.
pub(super) fn split_rules(
    format: RuleFileFormat,
    source: Option<&str>,
    text: &str,
) -> Vec<ImportCandidate> {
    let front = read_front_matter(format, text);
    let lines: Vec<&str> = front.body.lines().collect();
    let headings = find_headings(&lines);
    let mut out = Vec::new();
    for section in sections(&lines, &headings) {
        if out.len() >= IMPORT_MAX_CANDIDATES {
            break;
        }
        if let Some(candidate) = candidate(format, &section, &lines, &front, source) {
            out.push(candidate);
        }
    }
    out
}

fn find_headings(lines: &[&str]) -> Vec<Heading> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    for (index, line) in lines.iter().enumerate() {
        if let Some(open) = fence {
            if fence_close(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            continue;
        }
        if let Some((level, text)) = atx_heading(line) {
            found.push(Heading {
                index,
                level,
                text: clean_heading(text),
            });
        }
    }
    found
}

/// A lone top heading before any text is the document title: sections start one level down.
fn sections<'a>(lines: &[&str], headings: &'a [Heading]) -> Vec<Section<'a>> {
    let Some(min) = headings.iter().map(|heading| heading.level).min() else {
        return vec![Section {
            heading: None,
            start: 0,
            end: lines.len(),
        }];
    };
    let first = &headings[0];
    let lone_title = headings.len() > 1
        && first.level == min
        && headings
            .iter()
            .filter(|heading| heading.level == min)
            .count()
            == 1
        && lines[..first.index]
            .iter()
            .all(|line| line.trim().is_empty());
    let (title, cuts): (Option<&Heading>, Vec<&Heading>) = if lone_title {
        let rest = &headings[1..];
        let level = rest.iter().map(|heading| heading.level).min();
        let cuts = rest
            .iter()
            .filter(|heading| Some(heading.level) <= level)
            .collect();
        (Some(first), cuts)
    } else {
        let cuts = headings
            .iter()
            .filter(|heading| heading.level == min)
            .collect();
        (None, cuts)
    };
    let mut out = vec![Section {
        heading: title.map(|heading| heading.text.as_str()),
        start: title.map_or(0, |heading| heading.index + 1),
        end: cuts.first().map_or(lines.len(), |heading| heading.index),
    }];
    for (position, cut) in cuts.iter().enumerate() {
        out.push(Section {
            heading: Some(cut.text.as_str()),
            start: cut.index + 1,
            end: cuts
                .get(position + 1)
                .map_or(lines.len(), |next| next.index),
        });
    }
    out
}

fn candidate(
    format: RuleFileFormat,
    section: &Section<'_>,
    lines: &[&str],
    front: &FrontMatter,
    source: Option<&str>,
) -> Option<ImportCandidate> {
    let (text, words) = clean_body(&lines[section.start..section.end]);
    if words < IMPORT_MIN_WORDS {
        return None;
    }
    let title = section
        .heading
        .map(ToOwned::to_owned)
        .or_else(|| front.description.as_deref().map(clean_heading))
        .or_else(|| {
            (format == RuleFileFormat::CursorMdc)
                .then(|| file_title(source))
                .flatten()
        })
        .unwrap_or_else(|| make_title(first_text_line(&text)));
    let mut body = clip_section(&text);
    if !front.applies_to.is_empty() {
        body.push_str("\n\nApplies to: ");
        body.push_str(&front.applies_to.join(", "));
    }
    if let Some(path) = source {
        body.push_str("\n\n");
        body.push_str(&source_line(path, section.heading));
    }
    let body = make_body(&body);
    if title.is_empty() || !record_fields_ok(&title, &body, &[]) {
        return None;
    }
    let start = u32::try_from(section.start.saturating_sub(1)).unwrap_or(u32::MAX);
    Some(ImportCandidate {
        title,
        body,
        scope: front.scope.clone(),
        tags: Vec::new(),
        line: front.body_start_line.saturating_add(start),
    })
}

/// Kept lines (fences intact; checklists, link-only lines, comments and includes dropped)
/// and the number of rule-text words outside fences, headings and lead-ins.
fn clean_body(lines: &[&str]) -> (String, usize) {
    let mut kept: Vec<&str> = Vec::new();
    let mut words = 0;
    let mut fence: Option<&str> = None;
    let mut in_comment = false;
    for line in lines {
        if let Some(open) = fence {
            kept.push(line.trim_end());
            if fence_close(line, open) {
                fence = None;
            }
            continue;
        }
        if in_comment || html_comment_start(line) {
            in_comment = !line.contains("-->");
            continue;
        }
        if let Some(open) = fence_open(line) {
            fence = Some(open);
            kept.push(line.trim_end());
            continue;
        }
        if is_include_line(line) || is_checklist(line) || is_link_only(line) {
            continue;
        }
        if line.trim().is_empty() && kept.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        words += text_words(line);
        kept.push(line.trim_end());
    }
    (kept.join("\n").trim().to_owned(), words)
}

fn first_text_line(text: &str) -> &str {
    text.lines()
        .find(|line| text_words(line) > 0 && !is_lead_in(line))
        .unwrap_or(text)
}
