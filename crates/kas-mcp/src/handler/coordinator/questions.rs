//! Coordinator list / answer / escalate tools for open questions.

use crate::format::{app_err, map_app_result, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::question_fmt::{format_question_full, format_question_line};
use crate::handler::tool_prelude::*;
use crate::resolve::{project_scope, require_coord_caller};
use crate::tools::args::OptionArgs;
use kas_app::SaveAs;
use kas_domain::{AnswerSource, MemoryRecordId, QuestionId};
use schemars::JsonSchema;
use serde::Deserialize;
use std::str::FromStr;

const LIST_LIMIT: u32 = 50;

/// `list_questions` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ListQuestionsArgs {
    /// When true (default), only open and escalated questions.
    #[serde(default = "default_open_only")]
    pub open_only: bool,
    /// Return only this question, with its full text, context and answer.
    #[serde(default)]
    pub id: Option<String>,
}

fn default_open_only() -> bool {
    true
}

/// `answer_question` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AnswerQuestionArgs {
    /// Question id.
    pub id: String,
    /// Answer text.
    pub answer: String,
    /// Optional `fact`, `decision` or `rule`.
    #[serde(default)]
    pub save_as: Option<String>,
    /// Agent name or id whose reply is being relayed.
    #[serde(default)]
    pub from_agent: Option<String>,
    /// Memory record id cited as the answer source.
    #[serde(default)]
    pub record: Option<String>,
}

/// `escalate_question` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EscalateQuestionArgs {
    /// Question id.
    pub id: String,
    /// Optional note for the user.
    #[serde(default)]
    pub note: Option<String>,
    /// Up to 5 answers for the user to choose from.
    #[serde(default)]
    pub options: Vec<OptionArgs>,
    /// Whether several options can be chosen.
    #[serde(default)]
    pub multiple: bool,
}

#[tool_router(router = coord_questions_router, vis = "pub(crate)")]
impl McpHandler {
    /// Lists questions in the caller's project.
    #[tool(
        description = "List coordinator questions (open only by default), text shortened. id=<question id> returns one in full."
    )]
    async fn list_questions(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListQuestionsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(questions) = self.app.questions() else {
            return Ok(text_err("questions are not available"));
        };
        if let Some(raw) = args.id.as_deref() {
            let id = match parse_question_id(raw) {
                Ok(id) => id,
                Err(text) => return Ok(text_err(text)),
            };
            return Ok(match questions.get(project_scope(&caller), id).await {
                Ok(question) => text_ok(format_question_full(&self.app, &question).await),
                Err(err) => app_err(&err),
            });
        }
        match questions
            .list(caller.project_id, args.open_only, LIST_LIMIT)
            .await
        {
            Ok(rows) if rows.is_empty() => Ok(text_ok("(no questions)")),
            Ok(rows) => {
                let mut lines = Vec::with_capacity(rows.len());
                for question in &rows {
                    lines.push(format_question_line(&self.app, question).await);
                }
                Ok(text_ok(lines.join("\n")))
            }
            Err(err) => Ok(app_err(&err)),
        }
    }

    /// Answers an open or escalated question.
    #[tool(description = "Answer a coordinator question")]
    async fn answer_question(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AnswerQuestionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let (questions, id) = match open_question(self, &args.id) {
            Ok(ready) => ready,
            Err(text) => return Ok(text_err(text)),
        };
        let source = match answer_source(&self.app, caller.project_id, &args).await {
            Ok(source) => source,
            Err(text) => return Ok(text_err(text)),
        };
        let save_as = match parse_save_as(args.save_as.as_deref()) {
            Ok(save_as) => save_as,
            Err(text) => return Ok(text_err(text)),
        };
        Ok(map_app_result(
            questions
                .answer(project_scope(&caller), id, args.answer, source, save_as)
                .await,
            |outcome| {
                let mut text = format!("answered {}", outcome.question.id());
                if let Some(warning) = outcome.save_warning {
                    text.push('\n');
                    text.push_str(&warning);
                }
                text_ok(text)
            },
        ))
    }

    /// Escalates an open question to the user.
    #[tool(description = "Put a worker's question before the user, with options if you have them")]
    async fn escalate_question(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<EscalateQuestionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = coord_writer!(self, ctx);
        let opened = open_question(self, &args.id);
        let (questions, id) = match opened {
            Ok(ready) => ready,
            Err(text) => return Ok(text_err(text)),
        };
        Ok(map_app_result(
            questions
                .escalate_with(
                    project_scope(&caller),
                    id,
                    args.note,
                    args.options.into_iter().map(Into::into).collect(),
                    args.multiple,
                )
                .await,
            |question| text_ok(format!("escalated {}", question.id())),
        ))
    }
}

fn open_question<'a>(
    handler: &'a McpHandler,
    raw: &str,
) -> Result<(&'a kas_app::QuestionService, QuestionId), String> {
    let Some(questions) = handler.app.questions() else {
        return Err("questions are not available".into());
    };
    parse_question_id(raw).map(|id| (questions, id))
}

fn parse_question_id(raw: &str) -> Result<QuestionId, String> {
    QuestionId::from_str(raw.trim()).map_err(|_| format!("invalid question id `{raw}`"))
}

fn parse_save_as(raw: Option<&str>) -> Result<Option<SaveAs>, String> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some("fact") => Ok(Some(SaveAs::Fact)),
        Some("decision") => Ok(Some(SaveAs::Decision)),
        Some("rule") => Ok(Some(SaveAs::Rule)),
        Some(other) => Err(format!(
            "save_as must be fact, decision or rule, got `{other}`"
        )),
    }
}

async fn answer_source(
    app: &crate::app::McpApp,
    project: kas_domain::ProjectId,
    args: &AnswerQuestionArgs,
) -> Result<AnswerSource, String> {
    if let Some(record) = args
        .record
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let record = MemoryRecordId::from_str(record)
            .map_err(|_| format!("invalid memory record id `{record}`"))?;
        return Ok(AnswerSource::Memory { record });
    }
    if let Some(agent) = args
        .from_agent
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        let resolved = resolve_from_agent(app, project, agent).await?;
        return Ok(AnswerSource::Agent { id: resolved });
    }
    Ok(AnswerSource::Coordinator)
}

async fn resolve_from_agent(
    app: &crate::app::McpApp,
    project: kas_domain::ProjectId,
    raw: &str,
) -> Result<kas_domain::AgentId, String> {
    if let Ok(id) = kas_domain::AgentId::from_str(raw) {
        return app
            .agents()
            .get(kas_app::ProjectScope::Project(project), id)
            .await
            .map(|agent| agent.id())
            .map_err(|_| format!("unknown agent `{raw}`"));
    }
    let name = kas_domain::AgentName::new(raw).map_err(|_| format!("unknown agent `{raw}`"))?;
    let agent = app
        .deps()
        .agents
        .find_by_name(project, &name)
        .await
        .map_err(|err| err.to_string())?
        .ok_or_else(|| format!("unknown agent `{raw}`"))?;
    kas_app::ProjectScope::Project(project)
        .check(agent)
        .map(|agent| agent.id())
        .map_err(|_| format!("unknown agent `{raw}`"))
}
