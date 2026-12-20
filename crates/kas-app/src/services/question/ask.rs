//! File a worker question, reuse a previous answer, or wait for a live reply.

use super::QuestionService;
use super::types::AskResult;
use super::wait::WaitNotice;
use crate::{AppError, AppResult};
use kas_domain::{
    AgentId, AnswerSource, MessageKind, NewQuestion, Question, QuestionAnswer, QuestionId,
    Recipient, Sender, TaskStatus,
};

impl QuestionService {
    /// Asks the coordinator. Blocking calls wait up to [`super::QuestionPolicy::wait`].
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
        if let Some(open) = self.open_repeat(asker, &fingerprint).await? {
            self.send_repeat_note(project, asker, &text).await?;
            return Ok(AskResult::Filed {
                id: open.id(),
                related: Vec::new(),
            });
        }
        self.reject_if_full(asker).await?;
        if let Some(answered) = self.previous_answer(project, &fingerprint).await? {
            return self
                .reuse_previous(agent.id(), project, text, context, blocking, answered)
                .await;
        }
        self.file_new(agent.id(), project, text, context, blocking)
            .await
    }

    async fn open_repeat(&self, asker: AgentId, fingerprint: &str) -> AppResult<Option<Question>> {
        let since = self.now_minus(self.policy.repeat_window);
        let open = self.questions.list_open_by_asker(asker).await?;
        Ok(open.into_iter().find(|question| {
            question.fingerprint() == fingerprint && question.created_at() >= since
        }))
    }

    async fn reject_if_full(&self, asker: AgentId) -> AppResult<()> {
        let open = self.questions.list_open_by_asker(asker).await?;
        if open.len() >= self.policy.max_open_per_worker as usize {
            return Err(AppError::Validation("too many open questions".into()));
        }
        Ok(())
    }

    async fn previous_answer(
        &self,
        project: kas_domain::ProjectId,
        fingerprint: &str,
    ) -> AppResult<Option<Question>> {
        let since = self.now_minus(self.policy.previous_window);
        let Some(found) = self
            .questions
            .find_answered_by_fingerprint(project, fingerprint, since)
            .await?
        else {
            return Ok(None);
        };
        if found
            .stored_answer()
            .is_some_and(|answer| reusable(answer.source()))
        {
            Ok(Some(found))
        } else {
            Ok(None)
        }
    }

    async fn reuse_previous(
        &self,
        asker: AgentId,
        project: kas_domain::ProjectId,
        text: String,
        context: Option<String>,
        blocking: bool,
        previous: Question,
    ) -> AppResult<AskResult> {
        let answer = previous
            .stored_answer()
            .ok_or_else(|| AppError::Validation("previous question has no stored answer".into()))?;
        let mut question = self
            .new_question(asker, project, text, context, blocking)
            .await?;
        let reused = QuestionAnswer::new(
            answer.text().to_owned(),
            AnswerSource::Previous {
                question: previous.id(),
            },
            self.deps.clock.now(),
        )?;
        question.answer(reused.clone(), self.deps.clock.now())?;
        self.questions.save(&question).await?;
        self.publish(project, question.id());
        Ok(AskResult::Answered {
            id: question.id(),
            text: reused.text().to_owned(),
            source: reused.source().clone(),
        })
    }

    async fn file_new(
        &self,
        asker: AgentId,
        project: kas_domain::ProjectId,
        text: String,
        context: Option<String>,
        blocking: bool,
    ) -> AppResult<AskResult> {
        let related = self.related_hits(project, &text).await?;
        let coordinator = self.coordinator_id(project).await?;
        let mut question = self
            .new_question(asker, project, text.clone(), context.clone(), blocking)
            .await?;
        let rx = blocking.then(|| self.register_waiter(question.id()));
        let _guard = blocking.then(|| self.wait_guard(question.id()));
        self.questions.save(&question).await?;
        let message = self
            .send_question(project, asker, coordinator, &question, &related)
            .await?;
        question.set_inbox_message(message);
        self.questions.save(&question).await?;
        self.publish(project, question.id());
        if let Some(rx) = rx {
            return self.wait_for_answer(question.id(), rx).await;
        }
        Ok(AskResult::Filed {
            id: question.id(),
            related,
        })
    }

    async fn wait_for_answer(
        &self,
        id: QuestionId,
        rx: tokio::sync::oneshot::Receiver<WaitNotice>,
    ) -> AppResult<AskResult> {
        match tokio::time::timeout(self.policy.wait, rx).await {
            Ok(Ok(WaitNotice::Answer(answer))) => Ok(AskResult::Answered {
                id,
                text: answer.text().to_owned(),
                source: answer.source().clone(),
            }),
            Ok(Ok(WaitNotice::Closed(status))) => Ok(AskResult::Closed { id, status }),
            Ok(Err(_)) | Err(_) => Ok(AskResult::TimedOut { id }),
        }
    }

    async fn new_question(
        &self,
        asker: AgentId,
        project: kas_domain::ProjectId,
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
        project: kas_domain::ProjectId,
        asker: AgentId,
    ) -> AppResult<Option<kas_domain::TaskId>> {
        let tasks = self.deps.tasks.list_by_project(project).await?;
        Ok(tasks.into_iter().find_map(|task| {
            (task.assignee() == Some(asker) && *task.status() == TaskStatus::InProgress)
                .then_some(task.id())
        }))
    }

    async fn send_question(
        &self,
        project: kas_domain::ProjectId,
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
        project: kas_domain::ProjectId,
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
        project: kas_domain::ProjectId,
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

fn reusable(source: &AnswerSource) -> bool {
    matches!(
        source,
        AnswerSource::Coordinator | AnswerSource::User | AnswerSource::Agent { .. }
    )
}
