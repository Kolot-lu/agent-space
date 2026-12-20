//! Memory search hits and authored record views on the wire.

use crate::dto::Sender;
use crate::ids::{MemoryRecordId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Kind of an authored memory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    /// A project decision.
    Decision,
    /// A pointer to a contract.
    Contract,
    /// A durable fact.
    Fact,
    /// A known issue.
    KnownIssue,
    /// A learning from completed work.
    Learning,
    /// A project rule.
    Rule,
}

/// Lifecycle of a memory record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    /// Live and eligible for search.
    Active,
    /// Awaiting confirmation.
    Proposed,
    /// Replaced by a successor.
    Superseded,
    /// Withdrawn.
    Retired,
}

/// Kind filter used by memory search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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

/// Whether search used vectors or keyword-only fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    /// Keyword and vector lists were fused.
    Hybrid,
    /// Vectors were unavailable; keyword ranking only.
    KeywordOnly,
}

/// One search or browse hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MemoryHit {
    /// Search kind.
    pub kind: SearchKind,
    /// Authored record id; absent for symbols and summaries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record_id: Option<MemoryRecordId>,
    /// Hit title.
    pub title: String,
    /// Snippet of the body or symbol text.
    pub snippet: String,
    /// Repo-relative path, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// Fused score; absent when browsing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub score: Option<f64>,
    /// Title of the record this hit superseded, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub supersedes_title: Option<String>,
}

/// Hit count for one search kind, over the unfiltered query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct KindCount {
    /// Search kind.
    pub kind: SearchKind,
    /// Matching hits of this kind.
    pub count: u32,
}

/// Ranked hits, mode and chip counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct MemorySearchView {
    /// Hybrid or keyword-only.
    pub mode: SearchMode,
    /// Hits after the kind filter, in score or recency order.
    pub hits: Vec<MemoryHit>,
    /// Counts over all kinds for the same query.
    pub counts: Vec<KindCount>,
}

/// One version in a record's supersede chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RecordVersion {
    /// Version id.
    pub id: MemoryRecordId,
    /// Body of this version.
    pub body: String,
    /// Author of this version.
    pub author: Sender,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Status of this version.
    pub status: RecordStatus,
}

/// Inspector view of one authored record, with history newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemoryRecordView {
    /// Record id.
    pub id: MemoryRecordId,
    /// Record kind.
    pub kind: MemoryKind,
    /// Title.
    pub title: String,
    /// Body.
    pub body: String,
    /// Tags.
    pub tags: Vec<String>,
    /// Lifecycle status.
    pub status: RecordStatus,
    /// Author.
    pub author: Sender,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// First path link, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path: Option<String>,
    /// This record and its predecessors, newest first. `history[0]` is this record.
    pub history: Vec<RecordVersion>,
}
