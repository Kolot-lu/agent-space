//! Status words and emoji found in plan markdown.

use serde::{Deserialize, Serialize};

/// Status read from the markdown (or implied by a header).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    /// Not started.
    Todo,
    /// Work in progress.
    InProgress,
    /// Finished.
    Done,
}

const DONE_EMOJI: [char; 3] = ['✅', '☑', '✔'];
const DOING_EMOJI: [char; 3] = ['🚧', '🔄', '⏳'];
const TODO_EMOJI: [char; 3] = ['⬜', '☐', '⏸'];
const DONE_WORDS: [&str; 10] = [
    "done",
    "complete",
    "completed",
    "finished",
    "shipped",
    "готово",
    "сделано",
    "завершено",
    "завершена",
    "завершен",
];
const DOING_WORDS: [&str; 5] = ["wip", "in progress", "in-progress", "в работе", "doing"];
const TODO_WORDS: [&str; 6] = [
    "todo",
    "to do",
    "planned",
    "pending",
    "not started",
    "не начато",
];
const SEPARATORS: [&str; 4] = [" — ", " – ", " - ", ": "];

/// Extra lower-case status words from the caller (parse hints).
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Extra<'a> {
    pub(super) done: &'a [String],
    pub(super) todo: &'a [String],
}

fn word_status(candidate: &str, extra: Extra<'_>) -> Option<ImportStatus> {
    let word = candidate
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    if DONE_WORDS.contains(&word.as_str()) || extra.done.contains(&word) {
        Some(ImportStatus::Done)
    } else if DOING_WORDS.contains(&word.as_str()) {
        Some(ImportStatus::InProgress)
    } else if TODO_WORDS.contains(&word.as_str()) || extra.todo.contains(&word) {
        Some(ImportStatus::Todo)
    } else {
        None
    }
}

fn emoji_status(text: &str) -> Option<ImportStatus> {
    text.chars().find_map(|c| {
        if DONE_EMOJI.contains(&c) {
            Some(ImportStatus::Done)
        } else if DOING_EMOJI.contains(&c) {
            Some(ImportStatus::InProgress)
        } else if TODO_EMOJI.contains(&c) {
            Some(ImportStatus::Todo)
        } else {
            None
        }
    })
}

/// Contents of `(...)` and `[...]` groups.
fn bracket_groups(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut rest = text;
        while let Some(start) = rest.find(open) {
            let after = &rest[start + open.len_utf8()..];
            let Some(end) = after.find(close) else { break };
            out.push(&after[..end]);
            rest = &after[end + close.len_utf8()..];
        }
    }
    out
}

fn trailing_segment(text: &str) -> Option<&str> {
    SEPARATORS
        .iter()
        .filter_map(|sep| text.rfind(sep).map(|at| &text[at + sep.len()..]))
        .min_by_key(|tail| tail.len())
}

fn last_words(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = Vec::new();
    for n in 1..=2 {
        if words.len() >= n {
            out.push(words[words.len() - n..].join(" "));
        }
    }
    out
}

/// Explicit status in `text`: an emoji anywhere, or a status word in brackets, as the trailing
/// segment after a dash/colon, or as the last one or two words. `None` when nothing is marked.
#[must_use]
pub(super) fn marker(text: &str, extra: Extra<'_>) -> Option<ImportStatus> {
    if let Some(found) = emoji_status(text) {
        return Some(found);
    }
    let mut candidates: Vec<String> = bracket_groups(text)
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if let Some(tail) = trailing_segment(text) {
        candidates.push(tail.to_owned());
    }
    candidates.extend(last_words(text));
    candidates.iter().find_map(|c| word_status(c, extra))
}

/// `text` without status emoji, marker brackets and a trailing marker segment.
#[must_use]
pub(super) fn strip_markers(text: &str, extra: Extra<'_>) -> String {
    let mut out: String = text
        .chars()
        .filter(|c| !DONE_EMOJI.contains(c) && !DOING_EMOJI.contains(c) && !TODO_EMOJI.contains(c))
        .collect();
    for group in bracket_groups(&out.clone()) {
        if word_status(group, extra).is_some() {
            out = out
                .replace(&format!("({group})"), "")
                .replace(&format!("[{group}]"), "");
        }
    }
    if let Some(tail) = trailing_segment(&out).map(str::to_owned)
        && word_status(&tail, extra).is_some()
    {
        for sep in SEPARATORS {
            if let Some(head) = out.strip_suffix(&format!("{sep}{tail}")) {
                out = head.to_owned();
                break;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
