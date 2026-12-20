//! Duplicate, conflict and token helpers for project rules. Pure, no I/O.

use super::RuleScope;
use crate::{MemoryRecordId, PlanNodeId};
use std::collections::BTreeSet;

/// Jaccard similarity at or above this value, with matching negation, is a duplicate.
pub const DUPLICATE_MIN_SIMILARITY: f64 = 0.6;
/// Jaccard similarity at or above this value, with opposite negation, is a conflict.
pub const CONFLICT_MIN_SIMILARITY: f64 = 0.35;
/// Jaccard of [`rule_tokens`] at or above this value treats two review comments as the same correction.
pub const CORRECTION_SIMILARITY: f64 = 0.5;
/// Age in weeks after which an unmatched or unconfirmed rule is stale.
pub const STALE_WEEKS: u32 = 8;
/// Maximum duplicate/conflict issues kept from one check.
pub const CHECK_ISSUE_CAP: usize = 5;

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "in", "on", "at", "to", "for", "of", "with", "is",
    "are", "was", "were", "be", "been", "being", "this", "that", "these", "those", "it", "its",
    "as", "by", "from", "into", "than", "then", "so", "such", "only", "just", "also", "any", "all",
    "each", "can", "will", "should", "would", "may", "must", "do", "does", "did", "have", "has",
    "had", "you", "your", "we", "our", "they", "their", "when", "where", "why", "how", "what",
    "which", "who", "there", "here", "about", "over", "after", "before", "between", "under",
    "again", "once", "own", "same", "too", "very", "now",
];

const NEGATION_WORDS: &[&str] = &["never", "not", "no", "don't", "avoid", "without"];

/// How a candidate rule relates to an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleIssueKind {
    /// Near-identical wording with the same polarity.
    Duplicate,
    /// Similar wording with opposite polarity.
    Conflict,
}

/// One hygiene hit against an existing rule.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleIssue {
    /// Duplicate or conflict.
    pub kind: RuleIssueKind,
    /// Existing rule this hit refers to.
    pub other: MemoryRecordId,
    /// Title of that existing rule.
    pub other_title: String,
    /// Token Jaccard similarity, 0..=1, rounded to two decimals.
    pub similarity: f64,
}

/// Why an active rule may be out of date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StaleReason {
    /// Not matched by a task for this many weeks.
    Unmatched {
        /// Whole weeks since the last match, or since creation when never matched.
        weeks: u32,
    },
    /// Not confirmed for this many weeks.
    Unconfirmed {
        /// Whole weeks since the last confirmation, or since creation when never confirmed.
        weeks: u32,
    },
    /// Glob scope matches no tracked file.
    DeadGlob(String),
    /// Module scope names a plan node that no longer exists.
    MissingModule(PlanNodeId),
    /// Check reference whose file is no longer tracked.
    DeadCheck(String),
}

/// An active rule with at least one staleness reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleRule {
    /// Rule record id.
    pub id: MemoryRecordId,
    /// Rule title.
    pub title: String,
    /// Reasons in this order when present: unmatched, unconfirmed, dead glob, missing module,
    /// dead check.
    pub reasons: Vec<StaleReason>,
}

/// Jaccard similarity of [`rule_tokens`] for two texts, 0..=1, rounded to two decimals.
#[must_use]
pub fn rule_similarity(left: &str, right: &str) -> f64 {
    jaccard(&rule_tokens(left), &rule_tokens(right))
}

/// Lowercase words of at least two characters, minus stopwords and negation markers.
#[must_use]
pub fn rule_tokens(text: &str) -> BTreeSet<String> {
    raw_words(text)
        .into_iter()
        .filter(|word| word.chars().count() >= 2)
        .filter(|word| !STOPWORDS.contains(&word.as_str()))
        .filter(|word| !NEGATION_WORDS.contains(&word.as_str()))
        .collect()
}

/// True when `text` contains a negation marker or the phrases `do not` / `must not`.
#[must_use]
pub fn has_negation(text: &str) -> bool {
    let words = raw_words(text);
    if words
        .iter()
        .any(|word| NEGATION_WORDS.contains(&word.as_str()))
    {
        return true;
    }
    words
        .windows(2)
        .any(|pair| matches!((pair[0].as_str(), pair[1].as_str()), ("do" | "must", "not")))
}

/// True when the scopes are equal, or either scope is [`RuleScope::Project`].
#[must_use]
pub fn scopes_overlap(a: &RuleScope, b: &RuleScope) -> bool {
    a == b || matches!(a, RuleScope::Project) || matches!(b, RuleScope::Project)
}

/// Classifies `a` against `b` on `title + " " + body` texts. `None` when scopes do not overlap.
#[must_use]
pub fn classify_pair(
    a_text: &str,
    a_scope: &RuleScope,
    b_text: &str,
    b_scope: &RuleScope,
) -> Option<(RuleIssueKind, f64)> {
    if !scopes_overlap(a_scope, b_scope) {
        return None;
    }
    let similarity = jaccard(&rule_tokens(a_text), &rule_tokens(b_text));
    let same_polarity = has_negation(a_text) == has_negation(b_text);
    if similarity >= DUPLICATE_MIN_SIMILARITY && same_polarity {
        Some((RuleIssueKind::Duplicate, similarity))
    } else if similarity >= CONFLICT_MIN_SIMILARITY && !same_polarity {
        Some((RuleIssueKind::Conflict, similarity))
    } else {
        None
    }
}

fn jaccard(left: &BTreeSet<String>, right: &BTreeSet<String>) -> f64 {
    if left.is_empty() && right.is_empty() {
        return 1.0;
    }
    let intersection = count_as_f64(left.intersection(right).count());
    let union = count_as_f64(left.union(right).count());
    if union == 0.0 {
        return 0.0;
    }
    round_similarity(intersection / union)
}

fn count_as_f64(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

fn round_similarity(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn raw_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for ch in text.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() || ch == '\'' {
            current.push(ch);
        } else if !current.is_empty() {
            words.push(trim_apostrophes(&current));
            current.clear();
        }
    }
    if !current.is_empty() {
        words.push(trim_apostrophes(&current));
    }
    words.into_iter().filter(|word| !word.is_empty()).collect()
}

fn trim_apostrophes(word: &str) -> String {
    word.trim_matches('\'').to_owned()
}
