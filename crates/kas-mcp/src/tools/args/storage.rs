//! Storage and workspace tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `cleanup_storage` items: ids, or a bulk selector string.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum CleanupItemsArg {
    /// `"all_free"` or `"all_free_and_auto"`.
    Named(String),
    /// One or more storage item ids.
    Ids(Vec<String>),
}

/// `cleanup_storage` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CleanupStorageArgs {
    /// Item ids, or `"all_free"` / `"all_free_and_auto"`.
    pub items: CleanupItemsArg,
}

/// `request_workspace` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RequestWorkspaceArgs {
    /// Repository id; defaults to the agent's primary repo.
    #[serde(default)]
    pub repo: Option<String>,
    /// Branch to check out or create; defaults to today's naming.
    #[serde(default)]
    pub branch: Option<String>,
}

/// `release_workspace` / `sync_workspace` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct WorkspaceRepoArgs {
    /// Repository id; omit to act on every checkout.
    #[serde(default)]
    pub repo: Option<String>,
}
