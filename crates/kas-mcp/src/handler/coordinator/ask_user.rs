//! The coordinator asks the user. Allowed while autonomy is stopped: asking is how it
//! gets going again.

use crate::format::{app_err, text_err, text_ok};
use crate::handler::McpHandler;
use crate::handler::question_fmt::format_ask_user;
use crate::handler::tool_prelude::*;
use crate::resolve::require_coord_caller;
use crate::tools::args::AskUserArgs;
use kas_app::UserQuestion;

#[tool_router(router = coord_ask_user_router, vis = "pub(crate)")]
impl McpHandler {
    /// Puts questions before the user and returns at once.
    #[tool(
        description = "Ask the user 1-4 questions only they can decide; one notification. Returns at once: all answers arrive together as one mailbox message, so go on with work that does not need them, and do not repeat the question in your text. Offer options and mark one recommended. An earlier answer returned here is information, not permission for a new action: for an approval set ask_again."
    )]
    async fn ask_user(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<AskUserArgs>,
    ) -> Result<CallToolResult, McpError> {
        let caller = require_coord_caller(&ctx, &self.tokens)?;
        let Some(questions) = self.app.questions() else {
            return Ok(text_err("questions are not available"));
        };
        let asked = args
            .questions
            .into_iter()
            .map(|question| UserQuestion {
                text: question.text,
                context: question.context,
                options: question.options.into_iter().map(Into::into).collect(),
                multiple: question.multiple,
                ask_again: question.ask_again,
            })
            .collect();
        match questions.ask_user(caller.agent_id, asked).await {
            Ok(outcome) => Ok(text_ok(format_ask_user(&outcome))),
            Err(err) => Ok(app_err(&err)),
        }
    }
}
