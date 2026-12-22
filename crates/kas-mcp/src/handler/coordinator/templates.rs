//! Coordinator project-template MCP tools: list, preview and apply.

use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use kas_app::{ChangeOp, TemplateApplyReport, TemplatePreview, TemplateSummary};
use kas_domain::ChangeAuthor;
use schemars::JsonSchema;
use serde::Deserialize;

const UNAVAILABLE: &str = "templates are not available";

/// Arguments of `preview_template` and `apply_template`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct TemplateArgs {
    /// Template id from `list_templates`.
    pub template: String,
}

#[tool_router(router = coord_templates_router, vis = "pub(crate)")]
impl McpHandler {
    /// Starter and imported templates.
    #[tool(description = "List project templates: id, name, and what each one carries")]
    async fn list_templates(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        require_coord_caller(&ctx, &self.tokens)?;
        let Some(templates) = self.app.templates() else {
            return Ok(text_err(UNAVAILABLE));
        };
        Ok(match templates.list().await {
            Ok(list) => text_ok(format_list(&list)),
            Err(err) => app_err(&err),
        })
    }

    /// What applying a template would add, keep and skip.
    #[tool(
        description = "Preview applying a template to this project: lines to add (+), keep (~) or skip (=). Writes nothing"
    )]
    async fn preview_template(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<TemplateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(templates) = self.app.templates() else {
            return Ok(text_err(UNAVAILABLE));
        };
        Ok(
            match templates.preview(&args.template, caller.project_id).await {
                Ok(preview) => text_ok(format_preview(&preview)),
                Err(err) => app_err(&err),
            },
        )
    }

    /// Applies a template as one changeset; sensitive items wait for approval.
    #[tool(
        description = "Apply a template to this project as one changeset; sensitive items wait for the user's approval"
    )]
    async fn apply_template(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<TemplateArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let Some(templates) = self.app.templates() else {
            return Ok(text_err(UNAVAILABLE));
        };
        let author = ChangeAuthor::Agent {
            agent: caller.agent_id,
        };
        Ok(
            match templates
                .apply(&args.template, caller.project_id, author)
                .await
            {
                Ok(report) => text_ok(format_report(&report)),
                Err(err) => app_err(&err),
            },
        )
    }
}

fn format_list(list: &[TemplateSummary]) -> String {
    if list.is_empty() {
        return "no templates".into();
    }
    list.iter()
        .map(|item| {
            let c = item.counts;
            format!(
                "{} — {} ({} roles, {} rules, {} servers, {} skills)",
                item.id, item.name, c.roles, c.rules, c.mcp_servers, c.skills
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn format_preview(preview: &TemplatePreview) -> String {
    let mut lines = vec![format!(
        "{} to add, {} kept or already present",
        preview.added(),
        preview.skipped()
    )];
    for change in &preview.changes {
        let mark = match change.op {
            ChangeOp::Add => '+',
            ChangeOp::Keep => '~',
            ChangeOp::Same => '=',
        };
        if change.note.is_empty() {
            lines.push(format!("{mark} {}", change.label));
        } else {
            lines.push(format!("{mark} {} ({})", change.label, change.note));
        }
    }
    push_missing(&mut lines, &preview.missing_secrets);
    lines.join("\n")
}

fn format_report(report: &TemplateApplyReport) -> String {
    let mut lines = vec![format!(
        "applied {}, pending approval {}, skipped {}, failed {}",
        report.applied,
        report.pending,
        report.skipped,
        report.failed.len()
    )];
    if let Some(id) = report.changeset {
        lines.push(format!("changeset {id}"));
    }
    lines.extend(report.failed.iter().map(|line| format!("failed: {line}")));
    push_missing(&mut lines, &report.missing_secrets);
    lines.join("\n")
}

fn push_missing(lines: &mut Vec<String>, missing: &[String]) {
    if !missing.is_empty() {
        lines.push(format!("missing secrets: {}", missing.join(", ")));
    }
}
