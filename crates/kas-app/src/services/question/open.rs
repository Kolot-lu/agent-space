//! What a caller learns about other open questions, and how the user hears of new ones.

use super::QuestionService;
use super::types::OpenQuestion;
use crate::services::feed::append_feed_line;
use crate::{AppEvent, AppResult};
use kas_domain::{AgentId, FeedKind, ProjectId, Question};

/// Other open questions listed to a caller.
const LISTED: usize = 10;
/// Newest open questions looked at for that list.
const SCANNED: u32 = 50;
const SNIPPET: usize = 80;
const LISTED_CHARS: usize = 200;

impl QuestionService {
    /// Open questions of the project `agent` does not wait for, newest first.
    pub(super) async fn others(
        &self,
        project: ProjectId,
        agent: AgentId,
    ) -> AppResult<Vec<OpenQuestion>> {
        let open = self
            .questions
            .list_by_project(project, true, SCANNED)
            .await?;
        Ok(open
            .into_iter()
            .filter(|question| question.ask_of(agent).is_none())
            .take(LISTED)
            .map(|question| OpenQuestion {
                id: question.id(),
                text: question.text().chars().take(LISTED_CHARS).collect(),
            })
            .collect())
    }

    /// Feed lines and one notification for the questions that `agent` just put before the
    /// user. Nothing happens for an empty list.
    pub(super) async fn announce_to_user(
        &self,
        project: ProjectId,
        agent: AgentId,
        questions: &[Question],
    ) -> AppResult<()> {
        let Some(first) = questions.first() else {
            return Ok(());
        };
        for question in questions {
            let snippet: String = question.text().chars().take(SNIPPET).collect();
            append_feed_line(
                &self.deps,
                self.feed.as_ref(),
                project,
                FeedKind::Question {
                    question: question.id(),
                },
                Some(agent),
                &format!("waiting on user: {snippet}"),
                true,
            )
            .await?;
        }
        self.deps.bus.publish(AppEvent::QuestionsForUser {
            project,
            agent,
            first: first.id(),
            count: u32::try_from(questions.len()).unwrap_or(u32::MAX),
        });
        Ok(())
    }
}
