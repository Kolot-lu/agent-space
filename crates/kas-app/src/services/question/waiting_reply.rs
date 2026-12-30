//! A coordinator whose reply ends with a question for the user, but who did not use `ask_user`:
//! the question still reaches "Needs you" with a notification, so nobody misses it.

use super::QuestionService;
use super::types::UserQuestion;
use crate::AppResult;
use kas_domain::{AgentId, QuestionStatus};
use time::OffsetDateTime;

/// Marks an item KAS made from a coordinator's reply, so it can be told from a real `ask_user`.
pub const WAITING_REPLY_CONTEXT: &str = "Coordinator is waiting for your answer";

/// Most characters of the question paragraph kept (the question text allows 2000).
const KEEP_CHARS: usize = 1800;

/// The final paragraph of `reply` when it ends with a question mark, in any language.
///
/// Code blocks are ignored, and so is a paragraph that quotes someone (`>`). Only the last
/// paragraph counts, so a question asked in the middle of a reply is not one.
#[must_use]
pub fn final_question(reply: &str) -> Option<String> {
    let mut outside = String::new();
    let mut fenced = false;
    for line in reply.lines() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            // A fence ends the paragraph before and after it.
            outside.push_str("\n\n");
        } else if !fenced {
            outside.push_str(line);
            outside.push('\n');
        }
    }
    let last = paragraphs(&outside).last()?.trim().to_owned();
    if last.lines().all(|line| line.trim_start().starts_with('>')) {
        return None;
    }
    let closers = |c: char| c.is_whitespace() || "*_)]}\"'»”’“".contains(c);
    if !last.trim_end_matches(closers).ends_with(['?', '？', '؟']) {
        return None;
    }
    Some(tail_chars(&last, KEEP_CHARS))
}

fn paragraphs(text: &str) -> impl Iterator<Item = String> + '_ {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if !current.is_empty() {
                parts.push(current.join("\n"));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        parts.push(current.join("\n"));
    }
    parts.into_iter()
}

fn tail_chars(text: &str, keep: usize) -> String {
    let count = text.chars().count();
    if count <= keep {
        return text.to_owned();
    }
    let skipped: String = text.chars().skip(count - keep).collect();
    format!("…{}", skipped.trim_start())
}

impl QuestionService {
    /// A coordinator's turn ended. Items made from its earlier replies are done with: the user
    /// answered, replied in the Feed, or the coordinator went on. Then, when this reply ends with
    /// a question and the coordinator put no question before the user in this turn (the store
    /// knows: one it asked, or one it escalated, since `turn_started`), files that question
    /// and notifies the user.
    ///
    /// # Errors
    /// Storage failures; asking too many open questions is not an error here but logged.
    pub async fn coordinator_turn_ended(
        &self,
        coordinator: AgentId,
        final_reply: Option<&str>,
        turn_started: OffsetDateTime,
    ) -> AppResult<()> {
        self.close_waiting_replies(coordinator).await?;
        let Some(text) = final_reply.and_then(final_question) else {
            return Ok(());
        };
        if self.asked_user_since(coordinator, turn_started).await? {
            return Ok(());
        }
        let question = UserQuestion {
            text,
            context: Some(WAITING_REPLY_CONTEXT.to_owned()),
            ask_again: true,
            ..UserQuestion::default()
        };
        if let Err(err) = self.ask_user(coordinator, vec![question]).await {
            tracing::warn!(%coordinator, %err, "the coordinator's question was not filed");
        }
        Ok(())
    }

    /// Whether `coordinator` put a question before the user since `since`: one it asked itself
    /// (`ask_user`) or one it escalated (`escalate_question`). Items KAS made from replies do
    /// not count.
    async fn asked_user_since(
        &self,
        coordinator: AgentId,
        since: OffsetDateTime,
    ) -> AppResult<bool> {
        let project = self.load_agent(coordinator).await?.project_id();
        let recent = self.questions.list_by_project(project, false, 100).await?;
        Ok(recent.iter().any(|question| {
            question.context() != Some(WAITING_REPLY_CONTEXT)
                && ((question.asker() == coordinator && question.created_at() >= since)
                    || question.escalated_at().is_some_and(|at| at >= since))
        }))
    }

    /// Closes, without telling the coordinator, the open items made from its replies.
    ///
    /// # Errors
    /// Storage failures.
    pub async fn close_waiting_replies(&self, coordinator: AgentId) -> AppResult<()> {
        let open = self.questions.list_open_by_asker(coordinator).await?;
        for found in open
            .into_iter()
            .filter(|q| q.context() == Some(WAITING_REPLY_CONTEXT))
        {
            let project = {
                let _writes = self.writes.lock().await;
                let Some(mut question) = self.questions.get(found.id()).await? else {
                    continue;
                };
                if question.status() == QuestionStatus::Answered || !question.is_open() {
                    continue;
                }
                let at = self.deps.clock.now();
                // The coordinator wrote this line itself: nothing is sent back to it.
                for ask in question.asks() {
                    question.mark_delivered(ask.agent, at);
                }
                question.cancel(at)?;
                self.questions.save(&question).await?;
                question.project()
            };
            self.publish(project, found.id());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::final_question;

    #[test]
    fn a_closing_question_is_found() {
        let reply = "Done with the plan.\n\nShall I delete the 42 GB of build output?";
        assert_eq!(
            final_question(reply).as_deref(),
            Some("Shall I delete the 42 GB of build output?")
        );
        assert!(final_question("Готово.\n\nУдалить кэш сборки?").is_some());
        assert!(final_question("完成了。\n\n要删除吗？").is_some());
        assert!(final_question("Ok?**").is_some());
    }

    #[test]
    fn only_the_last_paragraph_counts() {
        assert!(final_question("Why is it slow?\n\nIt is done.").is_none());
        assert!(final_question("All done.").is_none());
        assert!(final_question("").is_none());
    }

    #[test]
    fn code_and_quotes_are_ignored() {
        assert!(final_question("Try:\n\n```\nwhat is this?\n```").is_none());
        assert!(final_question("You wrote:\n\n> Can you?").is_none());
        let reply = "Result:\n\n```\nx?\n```\n\nShould I go on?";
        assert_eq!(final_question(reply).as_deref(), Some("Should I go on?"));
    }

    #[test]
    fn a_very_long_paragraph_keeps_its_end() {
        let reply = format!("{} Really?", "word ".repeat(1000));
        let found = final_question(&reply).unwrap();
        assert!(found.chars().count() <= 1802);
        assert!(found.ends_with("Really?"));
    }
}
