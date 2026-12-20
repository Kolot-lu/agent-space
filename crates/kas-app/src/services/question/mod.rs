//! Worker questions to the coordinator: ask, answer, escalate and wait.

mod answer;
mod ask;
mod listen;
mod policy;
mod related;
mod save_as;
mod types;
mod wait;

pub use policy::QuestionPolicy;
pub use types::{AnswerOutcome, AskResult, SaveAs};

use crate::ports::{FeedRepo, QuestionRepo};
use crate::services::{MailboxService, MemoryService, RulesService};
use crate::{AppError, AppEvent, AppResult, Deps, ProjectScope};
use kas_domain::{Agent, AgentId, AgentKind, ProjectId, Question, QuestionId, QuestionStatus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;
use wait::WaitNotice;

/// Ask, answer and escalate worker questions to the project coordinator.
pub struct QuestionService {
    deps: Deps,
    questions: Arc<dyn QuestionRepo>,
    feed: Arc<dyn FeedRepo>,
    mailbox: Arc<MailboxService>,
    memory: Arc<MemoryService>,
    rules: Arc<RulesService>,
    policy: QuestionPolicy,
    waiters: Arc<Mutex<HashMap<QuestionId, oneshot::Sender<WaitNotice>>>>,
}

impl QuestionService {
    /// Builds the service with the default [`QuestionPolicy`].
    #[must_use]
    pub fn new(
        deps: Deps,
        questions: Arc<dyn QuestionRepo>,
        feed: Arc<dyn FeedRepo>,
        mailbox: Arc<MailboxService>,
        memory: Arc<MemoryService>,
        rules: Arc<RulesService>,
    ) -> Arc<Self> {
        let policy = QuestionPolicy::default();
        Self::with_policy(deps, questions, feed, mailbox, memory, rules, policy)
    }

    /// Builds the service with an explicit policy. Starts the asker-stopped listener.
    #[must_use]
    pub fn with_policy(
        deps: Deps,
        questions: Arc<dyn QuestionRepo>,
        feed: Arc<dyn FeedRepo>,
        mailbox: Arc<MailboxService>,
        memory: Arc<MemoryService>,
        rules: Arc<RulesService>,
        policy: QuestionPolicy,
    ) -> Arc<Self> {
        let service = Arc::new(Self {
            deps,
            questions,
            feed,
            mailbox,
            memory,
            rules,
            policy,
            waiters: Arc::new(Mutex::new(HashMap::new())),
        });
        listen::spawn(&service);
        service
    }

    /// Loads a question by id.
    ///
    /// # Errors
    /// [`AppError::NotFound`] when the id is missing or outside `scope`, or storage failures.
    pub async fn get(&self, scope: ProjectScope, id: QuestionId) -> AppResult<Question> {
        scope.check(self.load(id).await?)
    }

    /// Newest `limit` questions of `project`.
    ///
    /// # Errors
    /// Storage failures from the question repository.
    pub async fn list(
        &self,
        project: ProjectId,
        open_only: bool,
        limit: u32,
    ) -> AppResult<Vec<Question>> {
        self.questions
            .list_by_project(project, open_only, limit)
            .await
    }

    /// Moves an open or escalated question to Cancelled.
    ///
    /// # Errors
    /// Missing question, illegal transition, or storage failures.
    pub async fn cancel(&self, scope: ProjectScope, id: QuestionId) -> AppResult<Question> {
        self.close(scope, id, QuestionStatus::Cancelled).await
    }

    /// Moves an open or escalated question to Expired.
    ///
    /// # Errors
    /// Missing question, illegal transition, or storage failures.
    pub async fn expire(&self, id: QuestionId) -> AppResult<Question> {
        let question = self.load(id).await?;
        self.close_loaded(question, QuestionStatus::Expired).await
    }

    pub(super) async fn cancel_open_for_asker(&self, asker: AgentId) -> AppResult<()> {
        let open = self.questions.list_open_by_asker(asker).await?;
        for question in open {
            self.cancel(ProjectScope::Project(question.project()), question.id())
                .await?;
        }
        Ok(())
    }

    async fn close(
        &self,
        scope: ProjectScope,
        id: QuestionId,
        status: QuestionStatus,
    ) -> AppResult<Question> {
        let question = self.get(scope, id).await?;
        self.close_loaded(question, status).await
    }

    async fn close_loaded(
        &self,
        mut question: Question,
        status: QuestionStatus,
    ) -> AppResult<Question> {
        let id = question.id();
        let at = self.deps.clock.now();
        match status {
            QuestionStatus::Cancelled => question.cancel(at)?,
            QuestionStatus::Expired => question.expire(at)?,
            _ => {
                return Err(AppError::Validation(
                    "question close requires cancelled or expired".into(),
                ));
            }
        }
        self.questions.save(&question).await?;
        let _ = self.notify_waiter(id, WaitNotice::Closed(status));
        self.publish(question.project(), id);
        Ok(question)
    }

    async fn load(&self, id: QuestionId) -> AppResult<Question> {
        crate::services::lookup::not_found(
            "question",
            id.to_string(),
            self.questions.get(id).await?,
        )
    }

    async fn load_agent(&self, id: AgentId) -> AppResult<Agent> {
        match self.deps.agents.get(id).await? {
            Some(agent) => Ok(agent),
            None => Err(AppError::NotFound {
                entity: "agent",
                id: id.to_string(),
            }),
        }
    }

    async fn coordinator_id(&self, project: ProjectId) -> AppResult<AgentId> {
        let agents = self.deps.agents.list_by_project(project).await?;
        agents
            .into_iter()
            .find(|agent| agent.kind() == AgentKind::Coordinator)
            .map(|agent| agent.id())
            .ok_or(AppError::NotFound {
                entity: "coordinator",
                id: project.to_string(),
            })
    }

    fn publish(&self, project: ProjectId, question: QuestionId) {
        self.deps
            .bus
            .publish(AppEvent::QuestionChanged { project, question });
    }

    fn now_minus(&self, window: std::time::Duration) -> time::OffsetDateTime {
        let secs = i64::try_from(window.as_secs()).unwrap_or(i64::MAX);
        self.deps.clock.now() - time::Duration::seconds(secs)
    }
}
