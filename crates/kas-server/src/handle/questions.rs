//! UI commands for coordinator questions.

use super::{Handler, failure};
use crate::mapping;
use kas_domain::AnswerSource;
use kas_protocol::{CommandOutput, Outcome, ProjectId, QuestionId, SaveAsDto};

impl Handler {
    pub(super) async fn list_questions(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> Outcome {
        self.with_project_id(project, |id| async move {
            match self.questions.list(id, open_only, limit).await {
                Ok(rows) => Outcome::Success {
                    output: CommandOutput::Questions {
                        questions: rows.iter().map(mapping::question).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn get_question(&self, id: QuestionId) -> Outcome {
        self.with_parsed_question(id, |id| async move {
            match self.questions.get(id).await {
                Ok(question) => question_ok(&question),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn answer_question(
        &self,
        id: QuestionId,
        answer: String,
        save_as: Option<SaveAsDto>,
    ) -> Outcome {
        let save_as = save_as.map(mapping::save_as_in);
        self.with_parsed_question(id, |id| async move {
            match self
                .questions
                .answer(id, answer, AnswerSource::User, save_as)
                .await
            {
                Ok(outcome) => question_ok(&outcome.question),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn escalate_question(&self, id: QuestionId, note: Option<String>) -> Outcome {
        self.with_parsed_question(id, |id| async move {
            match self.questions.escalate(id, note).await {
                Ok(question) => question_ok(&question),
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn cancel_question(&self, id: QuestionId) -> Outcome {
        self.with_parsed_question(id, |id| async move {
            match self.questions.cancel(id).await {
                Ok(question) => question_ok(&question),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_parsed_question<F, Fut>(&self, id: QuestionId, f: F) -> Outcome
    where
        F: FnOnce(kas_domain::QuestionId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_question_id(&id) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }
}

fn question_ok(question: &kas_domain::Question) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Question {
            question: mapping::question(question),
        },
    }
}
