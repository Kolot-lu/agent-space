//! Answers that were already given to the same question.

use super::QuestionService;
use super::types::AskedUser;
use crate::AppResult;
use kas_domain::{AnswerSource, ProjectId, Question};
use time::OffsetDateTime;

impl QuestionService {
    /// Newest answered question with this text that may be reused for a worker.
    pub(super) async fn previous_answer(
        &self,
        project: ProjectId,
        fingerprint: &str,
    ) -> AppResult<Option<Question>> {
        let since = self.now_minus(self.policy.previous_window);
        let found = self
            .questions
            .find_answered_by_fingerprint(project, fingerprint, since)
            .await?;
        Ok(found.filter(|question| {
            question.stored_answer().is_some_and(|answer| {
                matches!(
                    answer.source(),
                    AnswerSource::Coordinator | AnswerSource::User | AnswerSource::Agent { .. }
                )
            })
        }))
    }

    /// The user's own answer to this text, when it is recent enough to tell the asker.
    /// A copy of it made for a worker leads back to the original and its time.
    pub(super) async fn user_answered_lately(
        &self,
        project: ProjectId,
        fingerprint: &str,
    ) -> AppResult<Option<AskedUser>> {
        let since = self.now_minus(self.policy.user_reuse_window);
        let mut found = self
            .questions
            .find_answered_by_fingerprint(project, fingerprint, since)
            .await?;
        if let Some(AnswerSource::Previous { question }) = found
            .as_ref()
            .and_then(Question::stored_answer)
            .map(kas_domain::QuestionAnswer::source)
        {
            found = self.questions.get(*question).await?;
        }
        Ok(found.and_then(|question| user_answer(&question, since)))
    }
}

fn user_answer(question: &Question, since: OffsetDateTime) -> Option<AskedUser> {
    let answer = question.stored_answer()?;
    (*answer.source() == AnswerSource::User && answer.at() >= since).then(|| AskedUser::Answered {
        id: question.id(),
        text: answer.text().to_owned(),
        at: answer.at(),
    })
}
