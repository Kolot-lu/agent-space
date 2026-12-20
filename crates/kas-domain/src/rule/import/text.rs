//! Title, body, tag slug and word-count helpers for rule import.

use crate::{MemoryKind, MemoryRecord, MemoryRecordId, NewRecord, ProjectId, Sender};
use time::OffsetDateTime;
use uuid::Uuid;

/// Minimum whitespace-separated words for a candidate to be kept.
pub(crate) const IMPORT_MIN_WORDS: usize = 3;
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

/// True when `text` has at least three words.
pub(super) fn enough_words(text: &str) -> bool {
    text.split_whitespace().count() >= IMPORT_MIN_WORDS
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
