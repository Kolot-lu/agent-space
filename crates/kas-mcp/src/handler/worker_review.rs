//! Worker `submit_review` MCP tool.

use crate::format::{app_err, bad_args, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::require_worker_caller;
use crate::tools::args::{SubmitFindingArgs, SubmitReviewArgs};
use kas_app::ReviewSubmit;
use kas_domain::{FindingSeverity, ReviewFinding, ReviewVerdict};

#[tool_router(router = worker_review_router, vis = "pub(crate)")]
impl McpHandler {
    /// Submits the running reviewer's verdict and findings.
    #[tool(description = "Submit a review verdict, summary and findings for the running review")]
    async fn submit_review(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<SubmitReviewArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_worker_caller(&ctx, &self.tokens)?;
        let Some(reviewer) = self.app.reviewer() else {
            return Ok(text_err("reviewer is not available"));
        };
        let input = match parse_submit(args) {
            Ok(input) => input,
            Err(err) => return Err(err),
        };
        match reviewer.submit(caller.agent_id, input).await {
            Ok(record) => Ok(text_ok(format!(
                "submitted review {}",
                record.state().name()
            ))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

fn parse_submit(args: SubmitReviewArgs) -> Result<ReviewSubmit, McpError> {
    let verdict = match args.verdict.trim() {
        "approve" => ReviewVerdict::Approve,
        "request_changes" => ReviewVerdict::RequestChanges,
        other => {
            return Err(bad_args(format!(
                "unknown verdict `{other}` (expected approve|request_changes)"
            )));
        }
    };
    let mut findings = Vec::new();
    for finding in args.findings {
        findings.push(parse_finding(finding)?);
    }
    Ok(ReviewSubmit {
        verdict,
        summary: args.summary,
        findings,
    })
}

fn parse_finding(finding: SubmitFindingArgs) -> Result<ReviewFinding, McpError> {
    let severity = match finding.severity.trim() {
        "blocker" => FindingSeverity::Blocker,
        "major" => FindingSeverity::Major,
        "minor" => FindingSeverity::Minor,
        "nit" => FindingSeverity::Nit,
        other => {
            return Err(bad_args(format!(
                "unknown severity `{other}` (expected blocker|major|minor|nit)"
            )));
        }
    };
    ReviewFinding::new(severity, finding.file, finding.line, &finding.text)
        .map_err(|err| bad_args(err.to_string()))
}
