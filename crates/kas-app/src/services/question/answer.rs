//! Answer a question, wake a waiter or deliver Answer mail, then optional save-as.

use super::QuestionService;
use super::types::{AnswerOutcome, SaveAs};
use super::wait::WaitNotice;
use crate::services::feed::append_feed_line;
use crate::{AppResult, ProjectScope};
use kas_domain::{
    AnswerSource, FeedKind, MessageKind, Question, QuestionAnswer, QuestionId, Recipient, Sender,
};

const FEED_SNIPPET: usize = 80;

impl QuestionService {
    /// Answers an open or escalated question.
    ///
    /// A live blocking waiter receives the answer and no `Answer` mail is sent.
    /// Save-as failures leave the answer in place and set [`AnswerOutcome::save_warning`].
    ///
    /// # Errors
    /// Missing question, illegal transition, invalid answer text, or storage failures.
    pub async fn answer(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        text: String,
        source: AnswerSource,
        save_as: Option<SaveAs>,
    ) -> AppResult<AnswerOutcome> {
        let mut question = self.get(scope, id).await?;
        self.check_answer_source(&question, &source).await?;
        let at = self.deps.clock.now();
        let stored = QuestionAnswer::new(text, source, at)?;
        question.answer(stored.clone(), at)?;
        self.questions.save(&question).await?;
        self.deliver_answer(&question, stored).await?;
        self.publish(question.project(), id);
        let save_warning = self.try_save_as(&question, save_as).await;
        Ok(AnswerOutcome {
            question,
            save_warning,
        })
    }

    /// Escalates an open question to the user and writes a feed line.
    ///
    /// A blocking wait keeps its original deadline.
    ///
    /// # Errors
    /// Missing question, illegal transition, over-long note, or storage failures.
    pub async fn escalate(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        note: Option<String>,
    ) -> AppResult<Question> {
        let mut question = self.get(scope, id).await?;
        question.escalate(note, self.deps.clock.now())?;
        self.questions.save(&question).await?;
        let snippet: String = question.text().chars().take(FEED_SNIPPET).collect();
        append_feed_line(
            &self.deps,
            self.feed.as_ref(),
            question.project(),
            FeedKind::Question { question: id },
            Some(question.asker()),
            &format!("waiting on user: {snippet}"),
            true,
        )
        .await?;
        self.publish(question.project(), id);
        Ok(question)
    }

    async fn check_answer_source(
        &self,
        question: &Question,
        source: &AnswerSource,
    ) -> AppResult<()> {
        let project = ProjectScope::Project(question.project());
        match source {
            AnswerSource::Memory { record } => {
                let loaded = self.memory.record(question.project(), *record).await?;
                project.check_ref(&loaded)
            }
            AnswerSource::Agent { id } => {
                let agent = self.load_agent(*id).await?;
                project.check_ref(&agent)
            }
            _ => Ok(()),
        }
    }

    async fn deliver_answer(&self, question: &Question, answer: QuestionAnswer) -> AppResult<()> {
        if self.notify_waiter(question.id(), WaitNotice::Answer(answer.clone())) {
            return Ok(());
        }
        let coordinator = self.coordinator_id(question.project()).await.ok();
        let from = coordinator.map_or(Sender::System, |id| Sender::Agent { id });
        self.mailbox
            .send(
                crate::ProjectScope::Project(question.project()),
                question.project(),
                from,
                Recipient::Agent {
                    id: question.asker(),
                },
                MessageKind::Answer,
                "answer".into(),
                answer.text().to_owned(),
                question.inbox_message(),
            )
            .await?;
        Ok(())
    }

    async fn try_save_as(&self, question: &Question, save_as: Option<SaveAs>) -> Option<String> {
        let save_as = save_as?;
        self.apply_save_as(question, save_as)
            .await
            .err()
            .map(|err| err.to_string())
    }
}
