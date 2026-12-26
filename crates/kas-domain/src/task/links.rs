//! Plan links, estimates and start/finish times on a task.

use super::{Estimate, Task, TaskCommand, TaskStatus};
use crate::{DomainError, PlanNodeId, SourceRef};
use time::OffsetDateTime;

const NODES_MAX: usize = 20;

impl Task {
    /// Plan nodes this task points at.
    #[must_use]
    pub fn nodes(&self) -> &[PlanNodeId] {
        &self.nodes
    }

    /// Optional size or hour estimate.
    #[must_use]
    pub fn estimate(&self) -> Option<Estimate> {
        self.estimate
    }

    /// When the task first entered [`TaskStatus::InProgress`].
    #[must_use]
    pub fn started_at(&self) -> Option<OffsetDateTime> {
        self.started_at
    }

    /// When the task entered [`TaskStatus::Done`].
    #[must_use]
    pub fn finished_at(&self) -> Option<OffsetDateTime> {
        self.finished_at
    }

    /// Applies a workflow command and records start/finish times.
    ///
    /// `started_at` is set on the first entry to [`TaskStatus::InProgress`].
    /// `finished_at` is set on entry to [`TaskStatus::Done`] and cleared if a done
    /// task is ever reopened.
    ///
    /// # Errors
    /// Returns [`DomainError::InvalidTransition`] when the command is not allowed.
    pub fn apply_at(
        &mut self,
        command: TaskCommand,
        now: OffsetDateTime,
    ) -> Result<(), DomainError> {
        let before = self.status.clone();
        self.apply(command)?;
        if matches!(self.status, TaskStatus::InProgress) && self.started_at.is_none() {
            self.started_at = Some(now);
        }
        if matches!(self.status, TaskStatus::Done) {
            self.finished_at = Some(now);
        } else if matches!(before, TaskStatus::Done) {
            self.finished_at = None;
        }
        Ok(())
    }

    /// Replaces linked plan nodes, deduplicating while keeping first-seen order.
    ///
    /// # Errors
    /// Returns [`DomainError::Invalid`] when more than 20 distinct nodes remain.
    pub fn set_nodes(&mut self, nodes: Vec<PlanNodeId>) -> Result<(), DomainError> {
        let deduped = super::dedupe_keep_first(nodes);
        if deduped.len() > NODES_MAX {
            return Err(DomainError::Invalid {
                field: "nodes",
                reason: "must have at most 20 nodes",
            });
        }
        self.nodes = deduped;
        Ok(())
    }

    /// Sets or clears the estimate. Hour values should be built with [`Estimate::from_hours`].
    pub fn set_estimate(&mut self, estimate: Option<Estimate>) {
        self.estimate = estimate;
    }

    /// Where an imported task came from (`plan.import`); `None` for hand-made tasks.
    #[must_use]
    pub fn import_source(&self) -> Option<&SourceRef> {
        self.import_source.as_ref()
    }
}
