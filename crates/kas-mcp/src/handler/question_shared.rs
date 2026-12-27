//! Question tools of both roles.

use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::tool_prelude::*;
use crate::resolve::caller_from_ctx;
use crate::tools::args::WithdrawQuestionArgs;
use kas_domain::QuestionId;
use std::str::FromStr;

#[tool_router(router = withdraw_question_router, vis = "pub(crate)")]
impl McpHandler {
    /// Stops waiting for a question; optionally waits for another instead.
    #[tool(
        description = "Stop waiting for a question you asked; if nobody else waits it is cancelled. join=<id of an open question that asks the same> gets you its answer instead."
    )]
    async fn withdraw_question(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<WithdrawQuestionArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = caller_from_ctx(&ctx, &self.tokens)?;
        let Some(questions) = self.app.questions() else {
            return Ok(text_err("questions are not available"));
        };
        let parse = |raw: &str| {
            QuestionId::from_str(raw.trim()).map_err(|_| format!("invalid question id `{raw}`"))
        };
        let ids = parse(&args.id).and_then(|id| {
            let join = args.join.as_deref().map(str::trim);
            let join = join.filter(|raw| !raw.is_empty()).map(parse).transpose()?;
            Ok((id, join))
        });
        let (id, join) = match ids {
            Ok(ids) => ids,
            Err(text) => return Ok(text_err(text)),
        };
        match questions.withdraw(caller.agent_id, id, join).await {
            Ok(()) => Ok(text_ok(join.map_or_else(
                || format!("withdrew {id}"),
                |other| format!("you now wait for {other} instead of {id}"),
            ))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}
