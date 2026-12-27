//! Agents stop waiting: on their own, when they stop, or when their task closes. A question
//! nobody waits for is cancelled.

use super::QuestionService;
use super::wait::WaitNotice;
use crate::{AppError, AppResult, ProjectScope};
use kas_domain::{
    AgentId, AgentKind, ProjectId, Question, QuestionAsk, QuestionId, QuestionStatus, TaskId,
};

/// Most open questions looked at when a task closes.
const SCANNED: u32 = 500;

impl QuestionService {
    /// Takes `agent` off the question. With `join` it waits for that open question instead,
    /// in the same place of the same call.
    ///
    /// # Errors
    /// The agent does not wait for the question, `join` is closed or the same question, a
    /// question is missing or of another project, or storage failures.
    pub async fn withdraw(
        &self,
        agent: AgentId,
        id: QuestionId,
        join: Option<QuestionId>,
    ) -> AppResult<()> {
        let caller = self.load_agent(agent).await?;
        let project = caller.project_id();
        let scope = ProjectScope::Project(project);
        let ask = {
            let _writes = self.writes.lock().await;
            let question = self.get(scope, id).await?;
            let ask = question
                .ask_of(agent)
                .filter(|_| question.is_open())
                .ok_or_else(|| {
                    AppError::Validation("you are not waiting for that question".into())
                })?;
            if let Some(target) = join {
                if target == id {
                    return Err(AppError::Validation("join another question".into()));
                }
                let other = self.get(scope, target).await?;
                self.move_to(project, other, ask.clone(), caller.kind())
                    .await?;
            }
            self.take_off(question, agent).await?;
            ask
        };
        self.deliver_group(ask.group, agent).await
    }

    async fn move_to(
        &self,
        project: ProjectId,
        mut target: Question,
        ask: QuestionAsk,
        kind: AgentKind,
    ) -> AppResult<()> {
        if !target.is_open() {
            return Err(AppError::Validation(
                "that question is closed; ask it again instead".into(),
            ));
        }
        let at = self.deps.clock.now();
        let agent = ask.agent;
        let (group, position) = (ask.group, ask.position);
        if target.ask_of(agent).is_none() {
            target.join(ask, at)?;
        }
        let newly = kind == AgentKind::Coordinator && target.to_user(group, position, at)?;
        self.questions.save(&target).await?;
        self.publish(project, target.id());
        if newly {
            self.announce_to_user(project, agent, std::slice::from_ref(&target))
                .await?;
        }
        Ok(())
    }

    /// A stopped agent no longer waits for the coordinator. What waits for the user stays.
    pub(super) async fn drop_stopped(&self, agent: AgentId) -> AppResult<()> {
        let mut left = Vec::new();
        {
            let _writes = self.writes.lock().await;
            for question in self.questions.list_open_by_asker(agent).await? {
                if question.status() != QuestionStatus::Open {
                    continue;
                }
                left.extend(self.take_off(question, agent).await?);
            }
        }
        for ask in left {
            self.deliver_group(ask.group, ask.agent).await?;
        }
        Ok(())
    }

    /// A removed agent waits for nothing, not even for the user.
    pub(super) async fn drop_removed(&self, agent: AgentId) -> AppResult<()> {
        let _writes = self.writes.lock().await;
        for question in self.questions.list_open_by_asker(agent).await? {
            self.take_off(question, agent).await?;
        }
        Ok(())
    }

    pub(super) async fn drop_deleted_task(&self, task: TaskId) -> AppResult<()> {
        let linked = self.questions.list_by_task(task).await?;
        match linked.first() {
            Some(question) => self.drop_task(question.project(), task).await,
            None => Ok(()),
        }
    }

    /// Takes off everybody who asked for the closed `task`.
    pub(super) async fn drop_task(&self, project: ProjectId, task: TaskId) -> AppResult<()> {
        let mut left = Vec::new();
        {
            let _writes = self.writes.lock().await;
            let open = self
                .questions
                .list_by_project(project, true, SCANNED)
                .await?;
            for question in open {
                let agents: Vec<AgentId> = question
                    .asks()
                    .into_iter()
                    .filter(|ask| ask.task == Some(task))
                    .map(|ask| ask.agent)
                    .collect();
                let id = question.id();
                for agent in agents {
                    // Loaded again: the previous agent's removal is already saved.
                    let current = self.get(ProjectScope::Project(project), id).await?;
                    left.extend(self.take_off(current, agent).await?);
                }
            }
        }
        for ask in left {
            self.deliver_group(ask.group, ask.agent).await?;
        }
        Ok(())
    }

    async fn take_off(
        &self,
        mut question: Question,
        agent: AgentId,
    ) -> AppResult<Option<QuestionAsk>> {
        let at = self.deps.clock.now();
        let Some(ask) = question.leave(agent, at) else {
            return Ok(None);
        };
        if question.unwanted() {
            question.cancel(at)?;
        }
        self.questions.save(&question).await?;
        let _ = self.notify_waiter(
            question.id(),
            agent,
            WaitNotice::Closed(QuestionStatus::Cancelled),
        );
        self.publish(question.project(), question.id());
        Ok(Some(ask))
    }
}
