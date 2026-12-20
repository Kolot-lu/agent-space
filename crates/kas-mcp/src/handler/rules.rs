//! Rule MCP tools: list matching rules, propose, list proposals, retire.

use kas_app::{RuleFilter, RuleInput, RuleView, RulesService};
use kas_domain::{AgentId, ProjectId, RecordStatus, RuleScope, RuleSource, Sender};
use std::str::FromStr;

use super::memory_context::assigned_task_id;
use crate::auth::ToolsetKind;
use crate::format::format_rule_proposals;
use crate::format::format_rules;
use crate::format::map_app_result;
use crate::format::rule_title;
use crate::format::text_err;
use crate::format::text_ok;
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::caller_from_ctx;
use crate::resolve::parse_memory_record_id;
use crate::resolve::require_coord_caller;
use crate::tools::args::{GetRulesArgs, ProposeRuleArgs, RetireRuleArgs};

const RULES_UNAVAILABLE: &str = "rules are not available";

#[tool_router(router = rules_router, vis = "pub(crate)")]
impl McpHandler {
    /// Active rules. A worker defaults to the rules that match the current task.
    #[tool(description = "Active project rules (scope?, tags?). Worker default: current task")]
    async fn get_rules(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<GetRulesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let Some(rules) = self.app.rules() else {
            return Ok(text_err(RULES_UNAVAILABLE));
        };
        let scope = match parse_scope(args.scope.as_deref()) {
            Ok(scope) => scope,
            Err(message) => return Ok(text_err(message)),
        };
        let listed = match caller.toolset {
            ToolsetKind::Worker => {
                worker_rules(self, rules, caller.project_id, caller.agent_id).await
            }
            ToolsetKind::Coordinator => {
                rules
                    .list(
                        caller.project_id,
                        RuleFilter {
                            statuses: Vec::new(),
                            tag: None,
                            scope: None,
                        },
                    )
                    .await
            }
        };
        Ok(map_app_result(listed, |views| {
            text_ok(format_rules(&filter_views(
                views,
                scope.as_ref(),
                args.tags.as_deref(),
            )))
        }))
    }

    /// Proposes a rule. Activation waits for the user.
    #[tool(
        description = "Propose a project rule (text, scope?, tags?, reason?). Waits for the user"
    )]
    async fn propose_rule(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ProposeRuleArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        match self.app.rules() {
            Some(rules) => propose_with(rules, caller, args).await,
            None => Ok(text_err(RULES_UNAVAILABLE)),
        }
    }
}

#[tool_router(router = rules_coord_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists proposed rules. Coordinator only.
    #[tool(description = "List proposed rules with reason and proposer")]
    async fn list_rule_proposals(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(service) = self.app.rules() else {
            return Ok(missing_rules());
        };
        Ok(map_app_result(
            service
                .list(
                    caller.project_id,
                    RuleFilter {
                        statuses: vec![RecordStatus::Proposed],
                        tag: None,
                        scope: None,
                    },
                )
                .await,
            |views| text_ok(format_rule_proposals(&views)),
        ))
    }

    /// Retires a rule. Coordinator only; does not activate.
    #[tool(description = "Retire a project rule")]
    async fn retire_rule(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RetireRuleArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        if let Some(found) = self.app.rules() {
            let id = parse_memory_record_id(&args.id)?;
            return Ok(map_app_result(
                found.retire(caller.project_id, id, args.reason).await,
                |()| text_ok(id.to_string()),
            ));
        }
        Ok(text_err(RULES_UNAVAILABLE))
    }
}

fn missing_rules() -> CallToolResult {
    text_err(RULES_UNAVAILABLE)
}

async fn propose_with(
    rules: &RulesService,
    caller: crate::auth::McpCaller,
    args: ProposeRuleArgs,
) -> Result<CallToolResult, McpError> {
    let scope = match parse_scope(args.scope.as_deref().or(Some("project"))) {
        Ok(Some(scope)) => scope,
        Ok(None) => RuleScope::Project,
        Err(message) => return Ok(text_err(message)),
    };
    let title = rule_title(&args.text);
    if title.is_empty() {
        return Ok(text_err("rule text must not be empty"));
    }
    let source = match caller.toolset {
        ToolsetKind::Coordinator => RuleSource::Coordinator,
        ToolsetKind::Worker => RuleSource::Agent,
    };
    Ok(map_app_result(
        rules
            .propose(
                caller.project_id,
                Sender::Agent {
                    id: caller.agent_id,
                },
                source,
                RuleInput {
                    title,
                    body: args.text,
                    scope,
                    tags: args.tags,
                    reason: args.reason,
                },
            )
            .await,
        |view| text_ok(format!("{} waits for the user", view.record.id())),
    ))
}

async fn worker_rules(
    handler: &McpHandler,
    rules: &RulesService,
    project: ProjectId,
    agent: AgentId,
) -> Result<Vec<RuleView>, kas_app::AppError> {
    let Some(task_id) = assigned_task_id(&handler.app, project, agent).await? else {
        return Ok(Vec::new());
    };
    let task = handler.app.tasks().get(task_id).await?;
    let target = rules.target_for_task(&task).await?;
    rules.for_target(project, &target).await
}

fn parse_scope(raw: Option<&str>) -> Result<Option<RuleScope>, String> {
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    RuleScope::from_str(raw)
        .map(Some)
        .map_err(|err| err.to_string())
}

fn filter_views(
    views: Vec<RuleView>,
    scope: Option<&RuleScope>,
    tags: Option<&[String]>,
) -> Vec<RuleView> {
    views
        .into_iter()
        .filter(|view| scope.is_none_or(|wanted| view.meta.scope() == wanted))
        .filter(|view| {
            tags.is_none_or(|wanted| {
                wanted
                    .iter()
                    .all(|tag| view.record.tags().iter().any(|seen| seen == tag))
            })
        })
        .collect()
}
