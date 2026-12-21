//! Reviewer MCP argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `submit_review` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SubmitReviewArgs {
    /// Verdict: `approve` or `request_changes`.
    pub verdict: String,
    /// Summary of the review.
    pub summary: String,
    /// Findings.
    #[serde(default)]
    pub findings: Vec<SubmitFindingArgs>,
}

/// One finding in `submit_review`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SubmitFindingArgs {
    /// Severity: `blocker`, `major`, `minor` or `nit`.
    pub severity: String,
    /// Optional file path.
    #[serde(default)]
    pub file: Option<String>,
    /// Optional line number.
    #[serde(default)]
    pub line: Option<u32>,
    /// Finding text.
    pub text: String,
}

/// `get_review` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GetReviewArgs {
    /// Task id.
    pub task: String,
}
