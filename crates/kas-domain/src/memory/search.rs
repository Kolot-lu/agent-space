//! Search chunks, queries and ranked hits.

use crate::{MemoryKind, MemoryRecordId};
use serde::{Deserialize, Serialize};

/// Kind filter used by memory search; MCP `kinds` uses these strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    /// Decision record.
    Decision,
    /// Contract record.
    Contract,
    /// Fact record.
    Fact,
    /// Known-issue record.
    KnownIssue,
    /// Learning record.
    Learning,
    /// Rule record.
    Rule,
    /// Code-map symbol.
    Symbol,
    /// Module or project summary.
    Summary,
}

impl SearchKind {
    /// Snake-case name, matching this type's serde representation.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Contract => "contract",
            Self::Fact => "fact",
            Self::KnownIssue => "known_issue",
            Self::Learning => "learning",
            Self::Rule => "rule",
            Self::Symbol => "symbol",
            Self::Summary => "summary",
        }
    }

    /// Authored-record kind, or `None` for symbols and summaries.
    #[must_use]
    pub const fn record_kind(self) -> Option<MemoryKind> {
        match self {
            Self::Decision => Some(MemoryKind::Decision),
            Self::Contract => Some(MemoryKind::Contract),
            Self::Fact => Some(MemoryKind::Fact),
            Self::KnownIssue => Some(MemoryKind::KnownIssue),
            Self::Learning => Some(MemoryKind::Learning),
            Self::Rule => Some(MemoryKind::Rule),
            Self::Symbol | Self::Summary => None,
        }
    }

    /// Every search kind, in chip order.
    #[must_use]
    pub const fn all() -> [Self; 8] {
        [
            Self::Decision,
            Self::Contract,
            Self::Fact,
            Self::KnownIssue,
            Self::Learning,
            Self::Rule,
            Self::Symbol,
            Self::Summary,
        ]
    }
}

impl From<MemoryKind> for SearchKind {
    fn from(kind: MemoryKind) -> Self {
        match kind {
            MemoryKind::Decision => Self::Decision,
            MemoryKind::Contract => Self::Contract,
            MemoryKind::Fact => Self::Fact,
            MemoryKind::KnownIssue => Self::KnownIssue,
            MemoryKind::Learning => Self::Learning,
            MemoryKind::Rule => Self::Rule,
        }
    }
}

/// Stable identity of the entity a search chunk was built from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChunkSource {
    /// Authored memory record.
    Record(MemoryRecordId),
    /// Code-map symbol.
    Symbol {
        /// Repo-relative file path.
        path: String,
        /// Qualified symbol name.
        qualified: String,
    },
    /// Module or project summary.
    Summary {
        /// Repo-relative folder path; `""` is the project overview.
        path: String,
    },
}

/// One searchable unit. `key` is stable so unchanged files are never re-embedded.
///
/// Keys: `rec:<id>` | `sym:<blob>:<qualified>` | `sum:<path>@<source_hash>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    /// Stable chunk key.
    pub key: String,
    /// Search kind of this chunk.
    pub kind: SearchKind,
    /// Entity the chunk was built from.
    pub source: ChunkSource,
    /// Optional repo-relative path.
    pub path: Option<String>,
    /// Short title shown in hits.
    pub title: String,
    /// Body text indexed for keyword and vector search.
    pub text: String,
}

/// Memory search request. Empty `kinds` means every kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryQuery {
    /// Free-text query.
    pub text: String,
    /// Kind filter; empty means all kinds.
    pub kinds: Vec<SearchKind>,
    /// Optional path prefix boost/filter.
    pub path: Option<String>,
    /// Requested hit limit; use [`Self::clamped_limit`].
    pub limit: usize,
}

impl MemoryQuery {
    /// Query over all kinds with the default limit of 10.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kinds: Vec::new(),
            path: None,
            limit: 10,
        }
    }

    /// Limit clamped to `1..=50`.
    #[must_use]
    pub fn clamped_limit(&self) -> usize {
        self.limit.clamp(1, 50)
    }
}

/// Whether search used vectors or keyword-only fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    /// Keyword and vector lists were fused.
    Hybrid,
    /// Vectors were unavailable; keyword ranking only.
    KeywordOnly,
}

/// One ranked search hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    /// Entity the hit came from.
    pub source: ChunkSource,
    /// Search kind.
    pub kind: SearchKind,
    /// Hit title.
    pub title: String,
    /// Snippet of at most 300 characters.
    pub snippet: String,
    /// Optional repo-relative path.
    pub path: Option<String>,
    /// Fused and boosted score.
    pub score: f64,
}

/// Ranked hits plus the mode that produced them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResults {
    /// Hits in score order.
    pub hits: Vec<SearchHit>,
    /// Hybrid or keyword-only.
    pub mode: SearchMode,
}

#[cfg(test)]
mod tests {
    use super::SearchKind;

    #[test]
    fn search_kind_label_matches_serde() {
        let kinds = [
            SearchKind::Decision,
            SearchKind::Contract,
            SearchKind::Fact,
            SearchKind::KnownIssue,
            SearchKind::Learning,
            SearchKind::Rule,
            SearchKind::Symbol,
            SearchKind::Summary,
        ];
        for kind in kinds {
            let serde = serde_json::to_value(kind).expect("serde");
            assert_eq!(kind.label(), serde.as_str().expect("string"));
        }
    }
}
