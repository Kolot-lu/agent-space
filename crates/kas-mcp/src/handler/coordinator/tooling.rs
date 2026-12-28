//! Coordinator MCP tools for listing and requesting project MCP servers.

use super::settings_text::format_item_results;
use super::tooling_text::{format_request, format_servers, format_skills};
use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::task_ref::task_id;
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use kas_app::McpRequest;
use kas_domain::{ChangeAuthor, ChangeKind, RoleFilter, RoleName, SkillName};
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;

const TOOLING_UNAVAILABLE: &str = "MCP servers are not available";
const SKILLS_UNAVAILABLE: &str = "skills are not available";
const SETTINGS_UNAVAILABLE: &str = "settings are not available";

/// `request_mcp_server` arguments. Exactly one of `catalog` or `json`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RequestMcpServerArgs {
    /// Optional rename.
    #[serde(default)]
    pub name: Option<String>,
    /// Catalog entry id.
    #[serde(default)]
    pub catalog: Option<String>,
    /// Pasted MCP JSON for one server.
    #[serde(default)]
    pub json: Option<String>,
    /// Role names. Empty means every role.
    #[serde(default)]
    pub roles: Vec<String>,
    /// Why the server is requested.
    pub reason: String,
    /// Env or header name → existing project secret name.
    #[serde(default)]
    pub secrets: BTreeMap<String, String>,
}

#[tool_router(router = coord_tooling_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists project MCP servers. Env and header values are never included.
    #[tool(
        description = "List MCP servers for this project (names, transport, roles, enabled, source, env/header names, secret names; never values)"
    )]
    async fn list_mcp_servers(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(tooling) = self.app.tooling() else {
            return Ok(text_err(TOOLING_UNAVAILABLE));
        };
        Ok(map_app_result(
            tooling
                .list_servers(project_scope(&caller), caller.project_id)
                .await,
            |servers| text_ok(format_servers(&servers)),
        ))
    }

    /// Proposes adding one MCP server. Sensitive: waits for the user.
    #[tool(
        description = "Request one MCP server (catalog or json, optional name, roles, reason, secrets mapping of env/header to existing secret names). Waits for the user's approval."
    )]
    async fn request_mcp_server(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RequestMcpServerArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        self.propose_mcp_request(caller.project_id, caller.agent_id, args)
            .await
    }

    /// Lists global and project skills visible in this project.
    #[tool(
        description = "List skills for this project (name, description, roles, enabled, source kind, global or project)"
    )]
    async fn list_skills(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let Some(tooling) = self.app.tooling() else {
            return Ok(text_err(SKILLS_UNAVAILABLE));
        };
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let listed = tooling
            .list_skills(project_scope(&caller), caller.project_id)
            .await;
        Ok(map_app_result(listed, |skills| {
            text_ok(format_skills(&skills))
        }))
    }

    /// Attaches a skill to a task. Safe: applied immediately.
    #[tool(description = "Attach a skill to a task (Safe; applied immediately)")]
    async fn attach_skill(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AttachSkillArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        self.propose_attach(caller.project_id, caller.agent_id, args)
            .await
    }
}

/// `attach_skill` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AttachSkillArgs {
    /// Task id.
    pub task: String,
    /// Skill name.
    pub skill: String,
}

impl McpHandler {
    async fn propose_mcp_request(
        &self,
        project: kas_domain::ProjectId,
        agent: kas_domain::AgentId,
        args: RequestMcpServerArgs,
    ) -> Result<CallToolResult, McpError> {
        let Some(tooling) = self.app.tooling() else {
            return Ok(text_err(TOOLING_UNAVAILABLE));
        };
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        let roles = match parse_roles(&args.roles) {
            Ok(roles) => roles,
            Err(message) => return Ok(text_err(message)),
        };
        let input = match tooling
            .input_for_request(
                kas_app::ProjectScope::Project(project),
                project,
                McpRequest {
                    name: args.name,
                    catalog: args.catalog,
                    json: args.json,
                    roles,
                    secrets: args.secrets,
                },
            )
            .await
        {
            Ok(input) => input,
            Err(err) => return Ok(app_err(&err)),
        };
        match changesets
            .propose(
                project,
                ChangeAuthor::Agent { agent },
                args.reason,
                vec![ChangeKind::AddMcpServer { input }],
            )
            .await
        {
            Ok(sheet) => Ok(text_ok(format_request(sheet.id()))),
            Err(err) => Ok(app_err(&err)),
        }
    }

    async fn propose_attach(
        &self,
        project: kas_domain::ProjectId,
        agent: kas_domain::AgentId,
        args: AttachSkillArgs,
    ) -> Result<CallToolResult, McpError> {
        let Some(changesets) = self.app.changesets() else {
            return Ok(text_err(SETTINGS_UNAVAILABLE));
        };
        let task = task_id(&self.app, project, &args.task).await?;
        let skill = SkillName::new(args.skill.trim())
            .map_err(|err| McpError::invalid_params(err.to_string(), None))?;
        match changesets
            .propose(
                project,
                ChangeAuthor::Agent { agent },
                format!("attach skill {}", skill.as_str()),
                vec![ChangeKind::AttachSkill { task, skill }],
            )
            .await
        {
            Ok(sheet) => Ok(text_ok(format!(
                "changeset {}\n{}",
                sheet.id(),
                format_item_results(&sheet)
            ))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}

fn parse_roles(raw: &[String]) -> Result<RoleFilter, String> {
    if raw.is_empty() {
        return Ok(RoleFilter::All);
    }
    let mut roles = Vec::with_capacity(raw.len());
    for name in raw {
        roles.push(RoleName::new(name).map_err(|err| err.to_string())?);
    }
    RoleFilter::new(RoleFilter::Roles(roles)).map_err(|err| err.to_string())
}
