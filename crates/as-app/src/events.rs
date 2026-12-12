//! In-process application event bus.

use as_domain::{
    Agent, AgentEvent, AgentId, Message, PermissionRequest, Project, ProjectId, Task, TaskId,
};

/// Application-level notification pushed after a successful mutation.
#[derive(Debug, Clone, PartialEq)]
pub enum AppEvent {
    /// A project was created or updated.
    ProjectSaved {
        /// Saved project.
        project: Project,
    },
    /// A project was deleted.
    ProjectDeleted {
        /// Deleted project id.
        id: ProjectId,
    },
    /// An agent was created or updated.
    AgentSaved {
        /// Saved agent.
        agent: Agent,
    },
    /// An agent was deleted.
    AgentDeleted {
        /// Deleted agent id.
        id: AgentId,
    },
    /// An agent timeline event was appended.
    AgentEventAppended {
        /// Appended event.
        event: AgentEvent,
    },
    /// A task was created or updated.
    TaskSaved {
        /// Saved task.
        task: Task,
    },
    /// A task was deleted.
    TaskDeleted {
        /// Deleted task id.
        id: TaskId,
    },
    /// A mailbox message was stored.
    MessageSaved {
        /// Saved message.
        message: Message,
    },
    /// A permission request was stored or updated.
    PermissionSaved {
        /// Saved permission request.
        request: PermissionRequest,
    },
}

/// Synchronous fan-out bus for [`AppEvent`]s; `publish` must never block.
pub trait EventBus: Send + Sync {
    /// Publishes an event to all current subscribers.
    fn publish(&self, event: AppEvent);

    /// Returns a stream of events published after this call.
    fn subscribe(&self) -> Box<dyn EventStream>;
}

/// Async consumer of events from an [`EventBus`].
#[async_trait::async_trait]
pub trait EventStream: Send {
    /// Next event published after `subscribe`; `None` when the bus is closed.
    async fn next(&mut self) -> Option<AppEvent>;
}
