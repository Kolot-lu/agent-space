//! Title, body, tag slug and word-count helpers for rule import.

use crate::{MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, Sender};
use time::OffsetDateTime;
use uuid::Uuid;

/// Minimum rule-text words for a section to be kept.
pub(crate) const IMPORT_MIN_WORDS: usize = 4;
/// Longest section text kept in a body before the source reference.
const SECTION_MAX_CHARS: usize = 1500;
const SOURCE_PREFIX: &str = "Source: ";
/// Maximum candidates returned from one file, in file order.
pub(crate) const IMPORT_MAX_CANDIDATES: usize = 200;
const TITLE_MAX_CHARS: usize = 120;
const BODY_MAX_CHARS: usize = 4000;
const TAG_MAX_CHARS: usize = 32;

/// Whitespace-collapsed first sentence, cut to 120 characters on a word boundary.
#[must_use]
pub fn make_title(item: &str) -> String {
    let sentence = first_sentence(item);
    clip_title(&collapse_ws(sentence))
}

/// Item text with nested indentation kept, cut to 4000 characters on a line boundary.
pub(super) fn make_body(item: &str) -> String {
    clip_body(item.trim_end())
}

/// Slug of a heading: lowercase ASCII words joined with `-`, at most 32 characters.
pub(super) fn heading_slug(heading: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in heading.chars() {
        if ch.is_ascii_alphanumeric() {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    let mut slug = words.join("-");
    if slug.chars().count() > TAG_MAX_CHARS {
        slug = slug.chars().take(TAG_MAX_CHARS).collect();
        while slug.ends_with('-') {
            slug.pop();
        }
    }
    if slug.is_empty() { None } else { Some(slug) }
}

/// Heading text without closing `#`s, emphasis marks or a trailing colon, cut like a title.
pub(super) fn clean_heading(text: &str) -> String {
    let text = text.trim_end_matches('#').trim().trim_matches(['*', '_']);
    clip_title(collapse_ws(text).trim_end_matches(':'))
}

/// Readable title from a rule file name (`code-style.mdc` → `Code style`).
pub(super) fn file_title(source: Option<&str>) -> Option<String> {
    let name = source?.rsplit('/').next()?;
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let words = collapse_ws(&stem.replace(['-', '_'], " "));
    let mut chars = words.chars();
    let first = chars.next()?;
    Some(clip_title(&format!(
        "{}{}",
        first.to_uppercase(),
        chars.as_str()
    )))
}

/// Section text cut to 1500 characters on a line boundary; an open fence is closed.
pub(super) fn clip_section(text: &str) -> String {
    if text.chars().count() <= SECTION_MAX_CHARS {
        return text.to_owned();
    }
    let mut kept = String::new();
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        if kept.chars().count() + line.chars().count() + 1 > SECTION_MAX_CHARS {
            break;
        }
        if let Some(open) = fence {
            if super::scan::fence_close(line, open) {
                fence = None;
            }
        } else {
            fence = super::scan::fence_open(line);
        }
        kept.push_str(line);
        kept.push('\n');
    }
    if let Some(open) = fence {
        kept.push_str(open);
        kept.push('\n');
    }
    kept.push('…');
    kept
}

/// `Source: <path> § <heading>` line that ties an imported rule to its file section.
pub(super) fn source_line(path: &str, heading: Option<&str>) -> String {
    match heading {
        Some(heading) => format!("{SOURCE_PREFIX}{path} § {heading}"),
        None => format!("{SOURCE_PREFIX}{path}"),
    }
}

/// Body without the trailing `Source:` reference, for text comparisons.
#[must_use]
pub fn without_import_source(body: &str) -> &str {
    if rule_import_source(body).is_none() {
        return body;
    }
    body.rsplit_once('\n')
        .map_or("", |(head, _)| head)
        .trim_end()
}

/// File and heading an imported rule came from: its last body line after `Source: `.
#[must_use]
pub fn rule_import_source(body: &str) -> Option<&str> {
    body.lines()
        .next_back()?
        .strip_prefix(SOURCE_PREFIX)
        .map(str::trim)
        .filter(|source| !source.is_empty())
}

/// True when title, body and tags pass memory-record validation.
pub(super) fn record_fields_ok(title: &str, body: &str, tags: &[String]) -> bool {
    MemoryRecord::new(
        MemoryRecordId::from_uuid(Uuid::nil()),
        ProjectId::from_uuid(Uuid::nil()),
        Sender::User,
        NewRecord {
            kind: MemoryKind::Rule,
            title: title.to_owned(),
            body: body.to_owned(),
            tags: tags.to_vec(),
            links: Vec::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .is_ok()
}

fn first_sentence(item: &str) -> &str {
    let line = item.lines().next().unwrap_or(item);
    let period = line.find(". ");
    let semi = line.find("; ");
    match (period, semi) {
        (Some(a), Some(b)) => &line[..a.min(b)],
        (Some(a), None) => &line[..a],
        (None, Some(b)) => &line[..b],
        (None, None) => line,
    }
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clip_title(title: &str) -> String {
    if title.chars().count() <= TITLE_MAX_CHARS {
        return title.to_owned();
    }
    let budget = TITLE_MAX_CHARS.saturating_sub(1);
    let taken: String = title.chars().take(budget).collect();
    let cut = taken
        .rfind(char::is_whitespace)
        .map(|index| taken[..index].trim_end())
        .filter(|prefix| !prefix.is_empty())
        .unwrap_or(taken.as_str());
    format!("{cut}…")
}

fn clip_body(body: &str) -> String {
    if body.chars().count() <= BODY_MAX_CHARS {
        return body.to_owned();
    }
    let mut kept = String::new();
    for line in body.split_inclusive('\n') {
        if kept.chars().count() + line.chars().count() > BODY_MAX_CHARS {
            break;
        }
        kept.push_str(line);
    }
    kept.trim_end_matches('\n').to_owned()
}
