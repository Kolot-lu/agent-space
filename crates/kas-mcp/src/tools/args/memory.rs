//! Memory tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `get_code_map` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetCodeMapArgs {
    /// Optional repository name or id.
    #[serde(default)]
    pub repo: Option<String>,
    /// Optional repo-relative path prefix, or `name:path`.
    #[serde(default)]
    pub path: Option<String>,
    /// Token budget for the rendered slice; omitted uses the service default.
    #[serde(default)]
    pub budget_tokens: Option<u32>,
}

/// `get_module_summary` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetModuleSummaryArgs {
    /// Repo-relative folder path; empty string is the project overview.
    pub path: String,
}

/// `search_memory` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SearchMemoryArgs {
    /// Free-text query.
    pub query: String,
    /// Optional kind filter (`decision`, `contract`, `fact`, `known_issue`, `learning`, `rule`, `symbol`, `summary`, `plan`).
    #[serde(default)]
    pub kinds: Option<Vec<String>>,
    /// Optional repo-relative path prefix, or `name:path`.
    #[serde(default)]
    pub path: Option<String>,
    /// Optional repository name or id.
    #[serde(default)]
    pub repo: Option<String>,
    /// Hit limit; omitted uses the service default of 10.
    #[serde(default)]
    pub limit: Option<u32>,
}

/// `get_memory_record` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetMemoryRecordArgs {
    /// Memory record id (uuid).
    pub id: String,
}

/// `get_task_context` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetTaskContextArgs {
    /// Task id, or its first 8 characters or more. Required for the coordinator; workers default to their assigned task.
    #[serde(default)]
    pub task_id: Option<String>,
}

/// One outgoing link on `remember`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum RememberLinkArgs {
    /// Repo-relative path with `/` separators.
    Path {
        /// Repo-relative path.
        path: String,
    },
    /// Linked task.
    Task {
        /// Task id, or its first 8 characters or more.
        task: String,
    },
    /// Linked memory record.
    Record {
        /// Memory record id (uuid).
        record: String,
    },
}

/// `remember` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RememberArgs {
    /// Record kind (`decision`, `contract`, `fact`, `known_issue`, `learning`, `rule`).
    pub kind: String,
    /// Short title.
    pub title: String,
    /// Record body.
    pub body: String,
    /// Optional tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional links.
    #[serde(default)]
    pub links: Vec<RememberLinkArgs>,
}

/// `supersede` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SupersedeArgs {
    /// Live record id to replace (uuid).
    pub record_id: String,
    /// New body for the successor.
    pub new_body: String,
}

/// `retire_memory` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RetireMemoryArgs {
    /// Active or proposed record id to withdraw (uuid).
    pub record_id: String,
}
