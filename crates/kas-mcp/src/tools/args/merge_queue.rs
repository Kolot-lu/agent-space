//! Merge-queue tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `cancel_merge` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct CancelMergeArgs {
    /// Task id, or its first 8 characters or more.
    pub task: String,
}

/// `retry_merge` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RetryMergeArgs {
    /// Merge-queue entry id (uuid).
    pub entry: String,
}

/// One merge check in `set_merge_checks`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct MergeCheckArg {
    /// Display name.
    pub name: String,
    /// Argument vector including the program.
    pub argv: Vec<String>,
}

/// `set_merge_checks` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SetMergeChecksArgs {
    /// Repository id (uuid).
    pub repo: String,
    /// Replacement check list.
    pub checks: Vec<MergeCheckArg>,
}
