//! Answer a question, wake or mail whoever waits, then optionally save the answer.
//! Also the hand-over of a worker's question to the user.

use super::QuestionService;
use super::types::{AnswerOutcome, SaveAs};
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{AnswerSource, Question, QuestionAnswer, QuestionId, QuestionOption};

impl QuestionService {
    /// Answers an open or escalated question.
    ///
    /// Whoever waits is told: a blocked call at once, the others by mail once nothing of
    /// their call is open. Save-as failures leave the answer in place and set
    /// [`AnswerOutcome::save_warning`].
    ///
    /// # Errors
    /// Missing question, illegal transition, invalid answer text, the coordinator answering
    /// its own question, or storage failures.
    pub async fn answer(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        text: String,
        source: AnswerSource,
        save_as: Option<SaveAs>,
    ) -> AppResult<AnswerOutcome> {
        if source == AnswerSource::User {
            return self
                .answer_as_user(scope, id, Vec::new(), text, save_as)
                .await;
        }
        let question = {
            let _writes = self.writes.lock().await;
            let question = self.get(scope, id).await?;
            self.check_answer_source(&question, &source).await?;
            self.refuse_own_question(&question).await?;
            let answer = QuestionAnswer::new(text, source, self.deps.clock.now())?;
            self.store_answer(question, answer).await?
        };
        self.finish_answer(question, save_as).await
    }

    /// The user's answer: chosen options, their own words, or both.
    ///
    /// # Errors
    /// Missing question, illegal transition, a choice the question does not offer, an empty
    /// answer, or storage failures.
    pub async fn answer_as_user(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        chosen: Vec<u32>,
        own_text: String,
        save_as: Option<SaveAs>,
    ) -> AppResult<AnswerOutcome> {
        let question = {
            let _writes = self.writes.lock().await;
            let question = self.get(scope, id).await?;
            let answer = question.user_answer(chosen, &own_text, self.deps.clock.now())?;
            self.store_answer(question, answer).await?
        };
        self.finish_answer(question, save_as).await
    }

    /// Escalates an open question to the user and notifies them.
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
        self.escalate_with(scope, id, note, Vec::new(), false).await
    }

    /// Like [`Self::escalate`], offering the user answers to choose from.
    ///
    /// # Errors
    /// As [`Self::escalate`], or invalid options.
    pub async fn escalate_with(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        note: Option<String>,
        options: Vec<QuestionOption>,
        multiple: bool,
    ) -> AppResult<Question> {
        let _writes = self.writes.lock().await;
        let mut question = self.get(scope, id).await?;
        let at = self.deps.clock.now();
        question.escalate(note, at)?;
        question.offer(options, multiple, at)?;
        self.questions.save(&question).await?;
        self.publish(question.project(), id);
        self.announce_to_user(
            question.project(),
            question.asker(),
            std::slice::from_ref(&question),
        )
        .await?;
        Ok(question)
    }

    async fn store_answer(
        &self,
        mut question: Question,
        answer: QuestionAnswer,
    ) -> AppResult<Question> {
        question.answer(answer, self.deps.clock.now())?;
        self.questions.save(&question).await?;
        Ok(question)
    }

    async fn finish_answer(
        &self,
        mut question: Question,
        save_as: Option<SaveAs>,
    ) -> AppResult<AnswerOutcome> {
        self.publish(question.project(), question.id());
        self.settle_or_log(&mut question).await;
        let save_warning = self.try_save_as(&question, save_as).await;
        Ok(AnswerOutcome {
            question,
            save_warning,
        })
    }

    /// The coordinator cannot decide what it asked the user.
    async fn refuse_own_question(&self, question: &Question) -> AppResult<()> {
        let Ok(coordinator) = self.coordinator_id(question.project()).await else {
            return Ok(());
        };
        if question.ask_of(coordinator).is_some() {
            return Err(AppError::Validation(
                "you asked the user this; withdraw_question first, then answer whoever still \
                 waits"
                    .into(),
            ));
        }
        Ok(())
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

    async fn try_save_as(&self, question: &Question, save_as: Option<SaveAs>) -> Option<String> {
        let save_as = save_as?;
        self.apply_save_as(question, save_as)
            .await
            .err()
            .map(|err| err.to_string())
    }
}
