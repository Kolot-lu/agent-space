//! Search chunks, queries and ranked hits.

use crate::{MemoryKind, MemoryRecordId, PhaseId, PlanNodeId, RepoId, TaskId};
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
    /// Plan node, phase or task spec.
    Plan,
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
            Self::Plan => "plan",
        }
    }

    /// Authored-record kind, or `None` for symbols, summaries and plan items.
    #[must_use]
    pub const fn record_kind(self) -> Option<MemoryKind> {
        match self {
            Self::Decision => Some(MemoryKind::Decision),
            Self::Contract => Some(MemoryKind::Contract),
            Self::Fact => Some(MemoryKind::Fact),
            Self::KnownIssue => Some(MemoryKind::KnownIssue),
            Self::Learning => Some(MemoryKind::Learning),
            Self::Rule => Some(MemoryKind::Rule),
            Self::Symbol | Self::Summary | Self::Plan => None,
        }
    }

    /// Every search kind, in chip order.
    #[must_use]
    pub const fn all() -> [Self; 9] {
        [
            Self::Decision,
            Self::Contract,
            Self::Fact,
            Self::KnownIssue,
            Self::Learning,
            Self::Rule,
            Self::Symbol,
            Self::Summary,
            Self::Plan,
        ]
    }
}

/// Plan entity a search chunk was built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlanRef {
    /// Plan tree node.
    Node(PlanNodeId),
    /// Plan phase.
    Phase(PhaseId),
    /// Task with a spec or a plan link.
    Task(TaskId),
}

impl PlanRef {
    /// Stable chunk key: `plan:node|phase|task:<id>@<h>` with `h` from [`plan_text_hash`].
    #[must_use]
    pub fn chunk_key(self, text: &str) -> String {
        let hash = plan_text_hash(text);
        match self {
            Self::Node(id) => format!("plan:node:{id}@{hash}"),
            Self::Phase(id) => format!("plan:phase:{id}@{hash}"),
            Self::Task(id) => format!("plan:task:{id}@{hash}"),
        }
    }
}

/// 16 lowercase hex chars of 64-bit FNV-1a over `text`.
#[must_use]
pub fn plan_text_hash(text: &str) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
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
    /// Plan node, phase or task.
    Plan(PlanRef),
}

/// One searchable unit. `key` is stable so unchanged files are never re-embedded.
///
/// Keys: `rec:<id>` | `sym:<repo>:<blob>:<qualified>` | `sum:<repo>:<path>@<source_hash>` |
/// `plan:node|phase|task:<id>@<h>`.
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
    /// Repository of a symbol or summary; `None` for project-level records and plan items.
    #[serde(default)]
    pub repo: Option<RepoId>,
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
    /// Optional repository filter; the path prefix applies inside that repo.
    #[serde(default)]
    pub repo: Option<RepoId>,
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
            repo: None,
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
    /// Repository of a symbol or summary hit; `None` for project-level records.
    #[serde(default)]
    pub repo: Option<RepoId>,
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
    use super::{PlanRef, SearchKind, plan_text_hash};
    use crate::PlanNodeId;

    #[test]
    fn search_kind_label_matches_serde() {
        for kind in SearchKind::all() {
            let serde = serde_json::to_value(kind).expect("serde");
            assert_eq!(kind.label(), serde.as_str().expect("string"));
        }
    }

    #[test]
    fn search_kind_all_has_plan_last() {
        let kinds = SearchKind::all();
        assert_eq!(kinds.len(), 9);
        assert_eq!(kinds.last().copied(), Some(SearchKind::Plan));
        assert_eq!(SearchKind::Plan.label(), "plan");
        assert_eq!(SearchKind::Plan.record_kind(), None);
    }

    #[test]
    fn plan_chunk_key_changes_iff_text_changes() {
        let id = PlanNodeId::from_uuid(uuid::Uuid::from_u128(1));
        let source = PlanRef::Node(id);
        let first = source.chunk_key("Login form [feature]");
        let same = source.chunk_key("Login form [feature]");
        let edited = source.chunk_key("Sign-in form [feature]");
        assert_eq!(first, same);
        assert_ne!(first, edited);
        assert!(first.starts_with("plan:node:"));
        assert_eq!(plan_text_hash("abc").len(), 16);
    }
}
