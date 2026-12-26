//! Text helpers for titles, phase headings and capped descriptions.

use super::status::{Extra, marker, strip_markers};

pub(super) const TEXT_CAP: usize = 3900;
pub(super) const TITLE_CAP: usize = 120;
const CUTS: [&str; 4] = [" — ", " – ", " - ", ": "];

pub(super) fn cut_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub(super) fn clean_md(text: &str) -> String {
    text.replace("**", "").replace("__", "").replace('`', "")
}

/// `(title, rest)` split at the first dash/colon that leaves a non-trivial head.
/// The parts of `text` outside backtick spans, joined by spaces.
pub(super) fn outside_code(text: &str) -> String {
    text.split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(_, part)| part)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` without `` `code spans` ``; the original when nothing else would be left.
fn without_code(text: &str) -> String {
    let kept = outside_code(text);
    if kept.split_whitespace().next().is_some() {
        kept
    } else {
        text.to_owned()
    }
}

pub(super) fn split_title(text: &str, extra: Extra<'_>) -> (String, String) {
    let cleaned = clean_md(&strip_markers(&without_code(text), extra));
    let cut = CUTS
        .iter()
        .filter_map(|sep| {
            cleaned
                .find(sep)
                .filter(|at| cleaned[..*at].chars().count() >= 3)
                .map(|at| (at, sep.len()))
        })
        .min_by_key(|(at, _)| *at);
    match cut {
        Some((at, len)) => (
            cut_chars(cleaned[..at].trim(), TITLE_CAP),
            cleaned[at + len..].trim().to_owned(),
        ),
        None => (cut_chars(cleaned.trim(), TITLE_CAP), String::new()),
    }
}

/// `(number, name)` for headings like `Phase 3 — Name`, `Фаза 2`.
pub(super) fn phase_of(text: &str, extra: Extra<'_>) -> Option<(u32, String)> {
    let lower = text.to_lowercase();
    let at = ["phase ", "фаза "].iter().find_map(|word| {
        lower
            .find(word)
            .filter(|at| *at <= 4)
            .map(|at| at + word.len())
    })?;
    let rest = &text[text.char_indices().nth(lower[..at].chars().count())?.0..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let number: u32 = digits.parse().ok()?;
    let name = strip_markers(
        rest[digits.len()..].trim_start_matches([' ', ':', '—', '–', '-', '.']),
        extra,
    );
    let name = clean_md(&name).trim().to_owned();
    let name = if name.is_empty()
        || (marker(&name, extra).is_some() && name.split_whitespace().count() <= 2)
    {
        format!("Phase {number}")
    } else {
        cut_chars(&name, 80)
    };
    Some((number, name))
}

pub(super) fn append(target: &mut String, text: &str) {
    if target.chars().count() + text.chars().count() + 1 > TEXT_CAP {
        return;
    }
    if !target.is_empty() {
        target.push('\n');
    }
    target.push_str(text);
}
