//! Project-rule commands, views and hygiene hits on the wire.

use crate::dto::{RecordStatus, Sender};
use crate::ids::{MemoryRecordId, PlanNodeId, UnixMillis};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a rule applies.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuleScope {
    /// Every task in the project.
    Project,
    /// Tasks assigned to this role.
    Role {
        /// Role name.
        value: String,
    },
    /// Tasks whose nodes (or ancestors) include this plan node.
    Module {
        /// Plan node id.
        value: PlanNodeId,
    },
    /// Tasks whose spec files match this glob.
    Glob {
        /// Repo-relative glob pattern.
        value: String,
    },
}

/// Who proposed or imported a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RuleSource {
    /// Added by the user.
    User,
    /// Proposed by the coordinator.
    Coordinator,
    /// Proposed by a worker agent.
    Agent,
    /// Imported from an existing rules file.
    Import,
    /// Proposed from a repeated correction.
    Correction,
}

/// Kind of automated check that can enforce a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CheckKind {
    /// Git hook.
    GitHook,
    /// Linter or clippy configuration.
    LintConfig,
    /// CI workflow step.
    CiStep,
    /// Daemon-side check before a task completes.
    Daemon,
}

/// Pointer to a check that enforces a rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct RuleCheck {
    /// Check kind.
    pub kind: CheckKind,
    /// Location or identifier of the check.
    pub reference: String,
}

/// Title, body, scope and tags for a new or edited rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleInput {
    /// One-line rule text.
    pub title: String,
    /// Details and rationale.
    pub body: String,
    /// Where the rule applies.
    pub scope: RuleScope,
    /// Record tags.
    pub tags: Vec<String>,
    /// Why the rule was proposed, if given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// A stored rule as the Rules screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleView {
    /// Rule record id.
    pub record_id: MemoryRecordId,
    /// One-line rule text.
    pub title: String,
    /// Details and rationale.
    pub body: String,
    /// Record tags.
    pub tags: Vec<String>,
    /// Lifecycle status.
    pub status: RecordStatus,
    /// Where the rule applies.
    pub scope: RuleScope,
    /// Who proposed or imported the rule.
    pub source: RuleSource,
    /// Proposal reason, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
    /// Who proposed the rule.
    pub proposed_by: Sender,
    /// Enforcing checks.
    pub enforced_by: Vec<RuleCheck>,
    /// Last confirmation time as Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_confirmed_at: Option<UnixMillis>,
    /// Last match time as Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_matched_at: Option<UnixMillis>,
    /// Creation time as Unix milliseconds.
    pub created_at: UnixMillis,
    /// Last content change as Unix milliseconds.
    pub updated_at: UnixMillis,
}

/// How a candidate rule relates to an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RuleIssueKind {
    /// Near-identical wording with the same polarity.
    Duplicate,
    /// Similar wording with opposite polarity.
    Conflict,
}

/// One hygiene hit against an existing rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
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
    DeadGlob {
        /// Pattern that matches nothing.
        value: String,
    },
    /// Module scope names a plan node that no longer exists.
    MissingModule {
        /// Missing plan node.
        value: PlanNodeId,
    },
    /// Check reference whose file is no longer tracked.
    DeadCheck {
        /// Check reference whose file is gone.
        value: String,
    },
}

/// An active rule with at least one staleness reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct StaleRule {
    /// Rule record id.
    pub id: MemoryRecordId,
    /// Rule title.
    pub title: String,
    /// Reasons in this order when present: unmatched, unconfirmed, dead glob, missing module,
    /// dead check.
    pub reasons: Vec<StaleReason>,
}

/// Duplicate or conflict between two Active rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RulePairIssue {
    /// Duplicate or conflict.
    pub kind: RuleIssueKind,
    /// First rule of the pair.
    pub a: RuleView,
    /// Second rule of the pair.
    pub b: RuleView,
    /// Token Jaccard similarity, 0..=1, rounded to two decimals.
    pub similarity: f64,
}

/// Source format of a rules file the user can import or export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RuleFileFormat {
    /// `AGENTS.md` in any folder.
    AgentsMd,
    /// `CLAUDE.md` in any folder.
    ClaudeMd,
    /// `.cursor/rules/<name>.mdc`.
    CursorMdc,
}

/// Tracked rules file the user can import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleImportSource {
    /// Repo-relative path.
    pub path: String,
    /// Detected file format.
    pub format: RuleFileFormat,
    /// Line count of the file, or 0 when it could not be read.
    pub lines: u32,
}

/// One import candidate with hygiene hits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RuleImportCandidate {
    /// One-line rule text.
    pub title: String,
    /// Whole item or paragraph text.
    pub body: String,
    /// File-level scope.
    pub scope: RuleScope,
    /// Heading tag, if any.
    pub tags: Vec<String>,
    /// 1-based start line of the item or paragraph.
    pub line: u32,
    /// Duplicate and conflict hits against existing rules.
    pub issues: Vec<RuleIssue>,
}

/// Preview of one source file split into candidates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct RuleImportPreview {
    /// Repo-relative path of the source file.
    pub path: String,
    /// Detected file format.
    pub format: RuleFileFormat,
    /// Candidates in file order.
    pub candidates: Vec<RuleImportCandidate>,
}

/// One rendered export file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleExportFile {
    /// Repo-relative path.
    pub path: String,
    /// File contents.
    pub content: String,
}

/// The newest coordinator review batch of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RuleBatch {
    /// Batch id to pass to `UndoRuleBatch`.
    pub batch_id: String,
    /// Unix milliseconds when the batch was applied.
    pub at_ms: i64,
    /// Rules the batch approved.
    pub approved: u32,
    /// Rules the batch rejected.
    pub rejected: u32,
    /// Rules still as the batch left them; an undo restores these.
    pub undoable: u32,
}
