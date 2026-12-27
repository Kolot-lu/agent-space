//! A worker's question: join the same open one, reuse an answer, or file it with the
//! coordinator, and wait for a live reply when asked to.

use super::QuestionService;
use super::types::AskResult;
use super::wait::{WaitNotice, Waiting};
use crate::{AppError, AppResult};
use kas_domain::{
    AgentId, AnswerSource, MessageKind, NewQuestion, ProjectId, Question, QuestionAnswer,
    QuestionAsk, QuestionGroupId, QuestionId, QuestionStatus, Recipient, Sender,
};

/// What is left to do once the question is settled or filed.
enum Step {
    Done(AskResult),
    Wait(Waiting),
}

impl QuestionService {
    /// Asks the coordinator. The same text as an open question joins it instead of adding
    /// one. Blocking calls wait up to [`super::QuestionPolicy::wait`].
    ///
    /// # Errors
    /// Missing asker or coordinator, too many open questions, domain validation, or storage
    /// failures.
    pub async fn ask(
        &self,
        asker: AgentId,
        text: String,
        context: Option<String>,
        blocking: bool,
    ) -> AppResult<AskResult> {
        let agent = self.load_agent(asker).await?;
        let project = agent.project_id();
        let fingerprint = kas_domain::question_fingerprint(&text);
        let step = {
            let _writes = self.writes.lock().await;
            let open = self
                .questions
                .find_open_by_fingerprint(project, &fingerprint)
                .await?;
            if let Some(open) = open {
                self.join_open(open, asker, &text, blocking).await?
            } else {
                self.reject_if_full(asker).await?;
                if let Some(answered) = self.previous_answer(project, &fingerprint).await? {
                    self.reuse_previous(asker, project, text, context, blocking, &answered)
                        .await?
                } else {
                    self.file_new(asker, project, text, context, blocking)
                        .await?
                }
            }
        };
        match step {
            Step::Done(result) => Ok(result),
            Step::Wait(waiting) => Ok(self.wait_for_answer(waiting).await),
        }
    }

    async fn join_open(
        &self,
        mut open: Question,
        asker: AgentId,
        text: &str,
        blocking: bool,
    ) -> AppResult<Step> {
        let project = open.project();
        let id = open.id();
        let waiting = if open.ask_of(asker).is_some() {
            if open.status() == QuestionStatus::Open {
                self.send_repeat_note(project, asker, text).await?;
            }
            None
        } else {
            self.reject_if_full(asker).await?;
            let ask = QuestionAsk {
                agent: asker,
                task: self.current_task(project, asker).await?,
                group: QuestionGroupId::from_uuid(self.deps.ids.next_uuid()),
                position: 0,
                delivered_at: None,
            };
            open.join(ask, self.deps.clock.now())?;
            let waiting = blocking.then(|| self.register_waiter(id, asker));
            self.questions.save(&open).await?;
            self.publish(project, id);
            waiting
        };
        Ok(match waiting {
            Some(waiting) => Step::Wait(waiting),
            None => Step::Done(AskResult::Filed {
                id,
                related: Vec::new(),
                others: self.others(project, asker).await?,
            }),
        })
    }

    async fn reject_if_full(&self, asker: AgentId) -> AppResult<()> {
        let open = self.questions.list_open_by_asker(asker).await?;
        if open.len() >= self.policy.max_open_per_worker as usize {
            return Err(AppError::Validation("too many open questions".into()));
        }
        Ok(())
    }

    async fn reuse_previous(
        &self,
        asker: AgentId,
        project: ProjectId,
        text: String,
        context: Option<String>,
        blocking: bool,
        previous: &Question,
    ) -> AppResult<Step> {
        let answer = previous
            .stored_answer()
            .ok_or_else(|| AppError::Validation("previous question has no stored answer".into()))?;
        let mut question = self
            .new_question(asker, project, text, context, blocking)
            .await?;
        let at = self.deps.clock.now();
        let reused = QuestionAnswer::new(
            answer.text().to_owned(),
            AnswerSource::Previous {
                question: previous.id(),
            },
            at,
        )?;
        question.answer(reused.clone(), at)?;
        // The call returns it, so no mail follows.
        question.mark_delivered(asker, at);
        self.questions.save(&question).await?;
        self.publish(project, question.id());
        Ok(Step::Done(AskResult::Answered {
            id: question.id(),
            text: reused.text().to_owned(),
            source: reused.source().clone(),
            earlier: (*answer.source() == AnswerSource::User).then(|| answer.at()),
        }))
    }

    async fn file_new(
        &self,
        asker: AgentId,
        project: ProjectId,
        text: String,
        context: Option<String>,
        blocking: bool,
    ) -> AppResult<Step> {
        let related = self.related_hits(project, &text).await?;
        let coordinator = self.coordinator_id(project).await?;
        let mut question = self
            .new_question(asker, project, text, context, blocking)
            .await?;
        let waiting = blocking.then(|| self.register_waiter(question.id(), asker));
        self.questions.save(&question).await?;
        let message = self
            .send_question(project, asker, coordinator, &question, &related)
            .await?;
        question.set_inbox_message(message);
        self.questions.save(&question).await?;
        self.publish(project, question.id());
        Ok(match waiting {
            Some(waiting) => Step::Wait(waiting),
            None => Step::Done(AskResult::Filed {
                id: question.id(),
                related,
                others: self.others(project, asker).await?,
            }),
        })
    }

    async fn wait_for_answer(&self, mut waiting: Waiting) -> AskResult {
        let id = waiting.id;
        match tokio::time::timeout(self.policy.wait, &mut waiting.notice).await {
            Ok(Ok(WaitNotice::Answer(answer))) => AskResult::Answered {
                id,
                text: answer.text().to_owned(),
                source: answer.source().clone(),
                earlier: None,
            },
            Ok(Ok(WaitNotice::Closed(status))) => AskResult::Closed { id, status },
            Ok(Err(_)) | Err(_) => AskResult::TimedOut { id },
        }
    }

    async fn new_question(
        &self,
        asker: AgentId,
        project: ProjectId,
        text: String,
        context: Option<String>,
        blocking: bool,
    ) -> AppResult<Question> {
        let task = self.current_task(project, asker).await?;
        Ok(Question::new(
            QuestionId::from_uuid(self.deps.ids.next_uuid()),
            NewQuestion {
                project,
                task,
                asker,
                text,
                context,
                blocking,
            },
            self.deps.clock.now(),
        )?)
    }

    async fn current_task(
        &self,
        project: ProjectId,
        asker: AgentId,
    ) -> AppResult<Option<kas_domain::TaskId>> {
        let tasks = self.deps.tasks.list_by_project(project).await?;
        Ok(kas_domain::current_task(&tasks, asker).map(kas_domain::Task::id))
    }

    async fn send_question(
        &self,
        project: ProjectId,
        asker: AgentId,
        coordinator: AgentId,
        question: &Question,
        related: &[(kas_domain::MemoryRecordId, String)],
    ) -> AppResult<kas_domain::MessageId> {
        let mut body = question.text().to_owned();
        if let Some(context) = question.context() {
            body.push_str("\n\n");
            body.push_str(context);
        }
        super::related::append_related(&mut body, related);
        let stored = self
            .send_to_coordinator(
                project,
                asker,
                coordinator,
                MessageKind::Question,
                "question",
                body,
            )
            .await?;
        stored
            .into_iter()
            .next()
            .map(|message| message.id())
            .ok_or_else(|| AppError::Validation("coordinator question was not stored".into()))
    }

    async fn send_repeat_note(
        &self,
        project: ProjectId,
        asker: AgentId,
        text: &str,
    ) -> AppResult<()> {
        let coordinator = self.coordinator_id(project).await?;
        let agent = self.load_agent(asker).await?;
        let body = format!("repeat question from {}: {text}", agent.name());
        self.send_to_coordinator(
            project,
            asker,
            coordinator,
            MessageKind::Note,
            "repeat question",
            body,
        )
        .await?;
        Ok(())
    }

    async fn send_to_coordinator(
        &self,
        project: ProjectId,
        asker: AgentId,
        coordinator: AgentId,
        kind: MessageKind,
        subject: &str,
        body: String,
    ) -> AppResult<Vec<kas_domain::Message>> {
        self.mailbox
            .send(
                crate::ProjectScope::Project(project),
                project,
                Sender::Agent { id: asker },
                Recipient::Agent { id: coordinator },
                kind,
                subject.into(),
                body,
                None,
            )
            .await
    }
}
