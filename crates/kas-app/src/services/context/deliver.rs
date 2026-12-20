//! Deliver a built pack to an agent and read the snapshot taken at assignment.

use super::ContextService;
use crate::ports::ContextSnapshot;
use crate::services::lookup::not_found;
use crate::{AppError, AppResult};
use kas_domain::{AgentId, ContextPack, MessageKind, Recipient, Sender, TaskId};

impl ContextService {
    /// Resolves the mailbox, builds the pack, sends the Note, then stores a snapshot.
    ///
    /// The mailbox Note uses the same title and body as the previous MCP delivery:
    /// subject `Task context for <task title>`, body that title line plus [`ContextPack::render`].
    /// Without [`Self::with_snapshots`] the pack is still sent. The snapshot is saved only after
    /// the mailbox send succeeds, so a missing mailbox or a failed send leaves no delivered row.
    ///
    /// # Errors
    /// Returns [`AppError::Validation`] when the mailbox is not wired (before the pack is built),
    /// [`AppError::NotFound`] when the task is missing, or failures from `build`, the mailbox
    /// send or the snapshot store.
    pub async fn deliver(
        &self,
        task: TaskId,
        to: AgentId,
        from: AgentId,
    ) -> AppResult<ContextPack> {
        let mailbox = self
            .mailbox
            .as_ref()
            .ok_or_else(|| AppError::Validation("mailbox is not wired".into()))?;
        let loaded = not_found("task", task.to_string(), self.deps.tasks.get(task).await?)?;
        let pack = self.build(task, None).await?;
        let heading = format!("Task context for {}", loaded.title().as_str());
        let body = format!("{heading}\n{}", pack.render());
        mailbox
            .send(
                loaded.project_id(),
                Sender::Agent { id: from },
                Recipient::Agent { id: to },
                MessageKind::Note,
                heading,
                body,
                None,
            )
            .await?;
        self.save_snapshot(task, to, &pack).await?;
        Ok(pack)
    }

    /// Latest snapshot for `task`, or `None` when snapshots are unwired or none exist.
    ///
    /// # Errors
    /// Returns storage failures from the snapshot repository.
    pub async fn at_start(&self, task: TaskId) -> AppResult<Option<ContextSnapshot>> {
        let Some(repo) = &self.snapshots else {
            return Ok(None);
        };
        repo.latest(task).await
    }

    async fn save_snapshot(
        &self,
        task: TaskId,
        agent: AgentId,
        pack: &ContextPack,
    ) -> AppResult<()> {
        let Some(repo) = &self.snapshots else {
            return Ok(());
        };
        repo.save(&ContextSnapshot {
            task,
            agent,
            pack: pack.clone(),
            delivered_at: self.deps.clock.now(),
        })
        .await
    }
}
