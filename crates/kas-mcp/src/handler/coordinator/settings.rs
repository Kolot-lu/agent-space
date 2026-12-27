//! Coordinator settings, onboarding and changeset MCP tools.

use super::access_note::open_agents_note;
use super::onboarding_text::{format_findings, onboard_counts};
use super::settings_text::{format_changeset, format_item_results, format_settings, parse_section};
use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::settings_parse::parse_change_items;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use kas_app::{ChangesetService, OnboardingService};
use kas_domain::{ChangeAuthor, ChangesetId, ProjectId};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;
use std::str::FromStr;

const SETTINGS_UNAVAILABLE: &str = "settings are not available";
const ONBOARDING_UNAVAILABLE: &str = "onboarding is not available";

/// `get_project_settings` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetProjectSettingsArgs {
    /// Section: all, roles, autonomy, rules, secrets, repos or changesets.
    #[serde(default)]
    pub section: Option<String>,
}

/// `propose_settings_change` arguments. Items use the domain `ChangeKind` serde shape.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ProposeSettingsChangeArgs {
    /// Why the batch is proposed.
    pub reason: String,
    /// Tagged JSON objects (`{"type":"set_role_model",...}`).
    pub items: Vec<Value>,
}

/// Changeset id argument.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ChangesetIdArgs {
    /// Changeset uuid.
    pub id: String,
}

/// `undo_change` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct UndoChangeArgs {
    /// Changeset uuid.
    pub id: String,
    /// Item index; omit to undo every applied item.
    #[serde(default)]
    pub index: Option<u16>,
}

#[tool_router(router = coord_settings_router, vis = "pub(crate)")]
impl McpHandler {
    /// Compact project settings. Secret values are never included.
    #[tool(
        description = "Get project settings (section?: all|roles|autonomy|rules|secrets|repos|changesets)"
    )]
    async fn get_project_settings(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetProjectSettingsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        let section = match parse_section(args.section.as_deref()) {
            Ok(section) => section,
            Err(message) => return Ok(text_err(message)),
        };
        match (
            changesets.settings_view(caller.project_id, section).await,
            self.app.projects().get(caller.project_id).await,
        ) {
            (Ok(view), Ok(project)) => {
                let mut text = format_settings(&view, &project);
                if let Some(line) = self.last_onboarding_line(caller.project_id).await {
                    text.push('\n');
                    text.push_str(&line);
                }
                Ok(text_ok(text))
            }
            (Err(err), _) | (_, Err(err)) => Ok(app_err(&err)),
        }
    }

    /// Proposes a settings changeset as the calling coordinator.
    #[tool(
        description = "Propose settings changes (reason, items[] tagged JSON). Safe items apply now; sensitive items wait for the user. set_repo_access takes access write, read, none or default."
    )]
    async fn propose_settings_change(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ProposeSettingsChangeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let kinds = match parse_change_items(&args.items) {
            Ok(kinds) => kinds,
            Err(message) => return Ok(text_err(message)),
        };
        self.propose_as(caller.project_id, caller.agent_id, args.reason, kinds)
            .await
    }

    /// Runs deterministic onboarding for every repo of the project.
    #[tool(description = "Onboard this project: scan repos and propose one settings changeset")]
    async fn onboard_project(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let Some(onboarding) = self.app.onboarding() else {
            return Ok(text_err(ONBOARDING_UNAVAILABLE));
        };
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        Ok(run_onboard(onboarding, changesets, caller.project_id, caller.agent_id).await)
    }

    /// Compact stored onboarding findings.
    #[tool(description = "Get onboarding findings for a changeset id (names and counts only)")]
    async fn get_onboarding_findings(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ChangesetIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        self.read_findings(caller.project_id, &args.id).await
    }

    /// Reason, author and per-item status of one changeset.
    #[tool(description = "Get a changeset reason, author and one line per item")]
    async fn changeset_status(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ChangesetIdArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        self.read_changeset(caller.project_id, &args.id).await
    }

    /// Undoes applied changeset items that have undo data.
    #[tool(description = "Undo applied items of a changeset (id, index?)")]
    async fn undo_change(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UndoChangeArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        self.undo_as(caller.project_id, &args.id, args.index).await
    }

    async fn propose_as(
        &self,
        project: ProjectId,
        agent: kas_domain::AgentId,
        reason: String,
        kinds: Vec<kas_domain::ChangeKind>,
    ) -> Result<CallToolResult, McpError> {
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        let note = match self.app.agents().list(project).await {
            Ok(agents) => open_agents_note(&kinds, &agents),
            Err(err) => return Ok(app_err(&err)),
        };
        Ok(map_app_result(
            changesets
                .propose(project, ChangeAuthor::Agent { agent }, reason, kinds)
                .await,
            |sheet| {
                let mut text = format!("changeset {}\n{}", sheet.id(), format_item_results(&sheet));
                if let Some(note) = note {
                    text.push('\n');
                    text.push_str(&note);
                }
                text_ok(text)
            },
        ))
    }

    async fn undo_as(
        &self,
        project: ProjectId,
        raw_id: &str,
        index: Option<u16>,
    ) -> Result<CallToolResult, McpError> {
        let Some((changesets, id)) = self.changesets_and_id(raw_id) else {
            return Ok(self.changeset_lookup_err(raw_id));
        };
        Ok(map_app_result(
            changesets.undo(project, id, index).await,
            |sheet| text_ok(format_item_results(&sheet)),
        ))
    }

    async fn read_findings(
        &self,
        project: ProjectId,
        raw_id: &str,
    ) -> Result<CallToolResult, McpError> {
        let Some(onboarding) = self.app.onboarding() else {
            return Ok(text_err(ONBOARDING_UNAVAILABLE));
        };
        let id = match parse_changeset_id(raw_id) {
            Ok(id) => id,
            Err(message) => return Ok(text_err(message)),
        };
        match (
            onboarding.findings(project, id).await,
            self.app.projects().get(project).await,
        ) {
            (Ok(rows), Ok(loaded)) => Ok(text_ok(format_findings(&rows, &loaded))),
            (Err(err), _) | (_, Err(err)) => Ok(app_err(&err)),
        }
    }

    async fn last_onboarding_line(&self, project: ProjectId) -> Option<String> {
        let run = self.app.onboarding()?.last_run(project).await.ok()?;
        Some(match run {
            Some(run) => format!(
                "onboarding last ran {} (changeset {})",
                crate::format::rfc3339(run.at),
                run.changeset
            ),
            None => "onboarding never ran".into(),
        })
    }

    fn changesets_and_id(&self, raw_id: &str) -> Option<(&ChangesetService, ChangesetId)> {
        Some((self.app.changesets()?, parse_changeset_id(raw_id).ok()?))
    }

    fn changeset_lookup_err(&self, raw_id: &str) -> CallToolResult {
        if self.app.changesets().is_none() {
            text_err(SETTINGS_UNAVAILABLE)
        } else {
            text_err(format!("invalid changeset id: {raw_id}"))
        }
    }

    async fn read_changeset(
        &self,
        project: ProjectId,
        raw_id: &str,
    ) -> Result<CallToolResult, McpError> {
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        let id = match parse_changeset_id(raw_id) {
            Ok(id) => id,
            Err(message) => return Ok(text_err(message)),
        };
        Ok(map_app_result(changesets.get(project, id).await, |sheet| {
            text_ok(format_changeset(&sheet))
        }))
    }
}

async fn run_onboard(
    onboarding: &OnboardingService,
    changesets: &ChangesetService,
    project: ProjectId,
    agent: kas_domain::AgentId,
) -> CallToolResult {
    let run = match onboarding
        .onboard(project, ChangeAuthor::Agent { agent })
        .await
    {
        Ok(run) => run,
        Err(err) => return app_err(&err),
    };
    let sheet = match changesets.get(project, run.id).await {
        Ok(sheet) => sheet,
        Err(err) => return app_err(&err),
    };
    let rules = onboard_counts(&sheet);
    text_ok(format!(
        "onboarding {}: {} repos, {rules} rules proposed",
        run.id,
        run.findings.len()
    ))
}

fn parse_changeset_id(raw: &str) -> Result<ChangesetId, String> {
    ChangesetId::from_str(raw.trim()).map_err(|_| format!("invalid changeset id: {raw}"))
}
