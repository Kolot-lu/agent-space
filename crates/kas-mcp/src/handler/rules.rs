//! Rule MCP tools: list matching rules, propose, list and review proposals, retire and stale.

mod review;

use kas_app::{RuleFilter, RuleInput, RuleSelector, RuleView, RulesService};
use kas_domain::{AgentId, MemoryRecordId, ProjectId, RecordStatus, RuleScope, RuleSource, Sender};
use std::str::FromStr;

use super::memory_context::current_task_id;
use crate::auth::ToolsetKind;
use crate::format::app_err;
use crate::format::format_proposal_summary;
use crate::format::format_propose_answer;
use crate::format::format_rule_proposals_page;
use crate::format::format_rules;
use crate::format::format_stale_rules;
use crate::format::map_app_result;
use crate::format::parse_rule_source;
use crate::format::rule_title;
use crate::format::text_err;
use crate::format::text_ok;
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::caller_from_ctx;
use crate::resolve::parse_memory_record_id;
use crate::resolve::require_coord_caller;
use crate::tools::args::{
    GetRulesArgs, ListRuleProposalsArgs, ProposeRuleArgs, RetireRuleArgs, ReviewRuleProposalsArgs,
};

const RULES_UNAVAILABLE: &str = "rules are not available";
/// More proposals than this are summarised unless the caller asks for the full list.
const COMPACT_ABOVE: usize = 20;
const PAGE_DEFAULT: usize = 50;
const PAGE_MAX: usize = 100;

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
            ToolsetKind::Coordinator => rules
                .list(
                    caller.project_id,
                    RuleFilter {
                        statuses: Vec::new(),
                        tag: None,
                        scope: None,
                    },
                )
                .await
                .map(|views| (String::new(), views)),
        };
        Ok(map_app_result(listed, |(heading, views)| {
            let listed = format_rules(&filter_views(views, scope.as_ref(), args.tags.as_deref()));
            text_ok(format!("{heading}{listed}"))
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
    #[tool(
        description = "Proposed rules. Many proposals (>20): a summary of counts by source, scope \
                       and tag plus a few titles; read more with full=true (paged: offset, \
                       limit), a source/tag/scope filter, or ids. Prefer deciding in bulk with \
                       review_rule_proposals selectors"
    )]
    async fn list_rule_proposals(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListRuleProposalsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(service) = self.app.rules() else {
            return Ok(missing_rules());
        };
        let selector = match list_selector(&args) {
            Ok(selector) => selector,
            Err(message) => return Ok(text_err(message)),
        };
        let ids = match parse_ids(args.ids.as_deref()) {
            Ok(ids) => ids,
            Err(message) => return Ok(text_err(message)),
        };
        let listed = service
            .list(
                caller.project_id,
                RuleFilter {
                    statuses: vec![RecordStatus::Proposed],
                    tag: None,
                    scope: None,
                },
            )
            .await;
        Ok(map_app_result(listed, |mut views| {
            views.retain(|view| selector.matches(view));
            if let Some(ids) = &ids {
                views.retain(|view| ids.contains(&view.record.id()));
            }
            if ids.is_none() && !args.full && views.len() > COMPACT_ABOVE {
                return text_ok(format_proposal_summary(&views));
            }
            let limit = args.limit.unwrap_or(PAGE_DEFAULT).clamp(1, PAGE_MAX);
            text_ok(format_rule_proposals_page(
                &views,
                args.offset.unwrap_or(0),
                limit,
            ))
        }))
    }

    /// Approves or rejects proposed rules on the user's behalf. Coordinator only.
    #[tool(
        description = "Decide rule proposals when the user asks you to triage: you decide, not \
                       recommend. selectors=[{select:{source?: import|agent|coordinator|user, tag?, \
                       scope?, all?}, decision: approve|reject, reason?}] decide every matching \
                       proposal in one cheap call; decisions=[{rule_id, decision, reason?}] apply \
                       after the selectors and override them (reject all imported except these: \
                       one call). Answer: counts plus failures. One feed line per call, shown \
                       with your reason; the user can undo each rule in Rules. Use \
                       list_rule_proposals summary first, not 150 ids"
    )]
    async fn review_rule_proposals(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ReviewRuleProposalsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(service) = self.app.rules() else {
            return Ok(missing_rules());
        };
        let reviews = match review::parse_reviews(args.decisions) {
            Ok(reviews) => reviews,
            Err(message) => return Ok(text_err(message)),
        };
        let selections = match review::parse_selections(args.selectors) {
            Ok(selections) => selections,
            Err(message) => return Ok(text_err(message)),
        };
        let applied = if selections.is_empty() {
            service.review_proposals(caller.project_id, reviews).await
        } else {
            service
                .review_selected(caller.project_id, selections, reviews)
                .await
        };
        match applied {
            Ok(results) => {
                review::post_feed_line(self, caller.project_id, caller.agent_id, &results).await;
                Ok(text_ok(review::format_results(&results)))
            }
            Err(err) => Ok(app_err(&err)),
        }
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

    /// Lists active rules that look unused, unconfirmed or point at gone paths.
    #[tool(description = "List possibly stale active rules")]
    async fn list_stale_rules(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        match self.app.rules() {
            Some(service) => Ok(map_app_result(
                service.stale(caller.project_id).await,
                |rules| text_ok(format_stale_rules(&rules)),
            )),
            None => Ok(missing_rules()),
        }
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
    let input = RuleInput {
        title,
        body: args.text,
        scope,
        tags: args.tags,
        reason: args.reason,
    };
    match rules
        .propose(
            caller.project_id,
            Sender::Agent {
                id: caller.agent_id,
            },
            source,
            input.clone(),
        )
        .await
    {
        Ok(view) => {
            let issues = rules
                .check(caller.project_id, &input, Some(view.record.id()))
                .await;
            Ok(map_app_result(issues, |found| {
                text_ok(format_propose_answer(view.record.id(), &found))
            }))
        }
        Err(err) => Ok(app_err(&err)),
    }
}

async fn worker_rules(
    handler: &McpHandler,
    rules: &RulesService,
    project: ProjectId,
    agent: AgentId,
) -> Result<(String, Vec<RuleView>), kas_app::AppError> {
    let Some(task_id) = current_task_id(&handler.app, project, agent).await? else {
        return Ok((String::new(), Vec::new()));
    };
    let task = handler
        .app
        .tasks()
        .get(kas_app::ProjectScope::Project(project), task_id)
        .await?;
    let target = rules.target_for_task(&task).await?;
    let heading = format!("rules for task {task_id} \"{}\"\n", task.title().as_str());
    Ok((heading, rules.for_target(project, &target).await?))
}

fn list_selector(args: &ListRuleProposalsArgs) -> Result<RuleSelector, String> {
    Ok(RuleSelector {
        source: args.source.as_deref().map(parse_rule_source).transpose()?,
        tag: args.tag.clone().filter(|tag| !tag.trim().is_empty()),
        scope: parse_scope(args.scope.as_deref())?,
        all: true,
    })
}

fn parse_ids(raw: Option<&[String]>) -> Result<Option<Vec<MemoryRecordId>>, String> {
    raw.map(|ids| {
        ids.iter()
            .map(|id| {
                MemoryRecordId::from_str(id.trim()).map_err(|_| format!("invalid rule id: {id}"))
            })
            .collect()
    })
    .transpose()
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
