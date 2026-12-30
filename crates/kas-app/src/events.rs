//! In-process application event bus.

use crate::ports::{CommandLimits, InstallProgress, ProviderSetupStatus, SystemLoad};
use kas_domain::{
    Agent, AgentEvent, AgentId, BudgetStatus, ChangesetId, ClientKey, CommandRun, FeedEntry,
    ForgeLink, MergeEntry, Message, PermissionRequest, Project, ProjectId, ProviderId, QuestionId,
    QueuedPrompt, Report, SecretId, Task, TaskId,
};
use std::sync::Arc;
use tokio::sync::broadcast;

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
    /// The coordinator changed project name, description or icon (one-step undo available).
    ProjectIdentityChangedByCoordinator {
        /// Project after the coordinator edit.
        project: Project,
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
    /// A provider's setup snapshot changed (binary choice, API key or install).
    ProviderStateChanged {
        /// Snapshot after the change. Never includes secret values.
        status: ProviderSetupStatus,
    },
    /// Byte / step progress for an in-flight app-managed install.
    ProviderInstallProgress {
        /// Provider being installed.
        provider: ProviderId,
        /// Latest progress sample (throttled by the setup service).
        progress: InstallProgress,
    },
    /// The stored model catalog for a provider was refreshed successfully.
    ProviderModelsChanged {
        /// Provider whose catalog changed.
        provider: ProviderId,
    },
    /// An agent's queued prompts changed (queued, edited, removed or sent).
    PromptQueueChanged {
        /// Agent whose queue changed.
        agent: AgentId,
        /// The whole queue after the change, oldest first.
        items: Vec<QueuedPrompt>,
    },
    /// The stored account-usage snapshot for a provider was replaced.
    AccountUsageChanged {
        /// Provider whose snapshot changed.
        provider: ProviderId,
    },
    /// Model defaults or role overrides changed. `None`: global defaults; `Some`: that project's
    /// defaults or role overrides. Clients refetch with `GetModelSettings`.
    ModelSettingsChanged {
        /// Project whose settings changed, or `None` for global defaults.
        project: Option<ProjectId>,
    },
    /// A command run was created or its status/progress changed.
    CommandSaved {
        /// Command run snapshot after the change.
        run: CommandRun,
    },
    /// System load sample while commands are queued/running (and once after empty).
    SystemLoadSampled {
        /// Latest load sample.
        load: SystemLoad,
        /// Currently running heavy commands.
        running_heavy: u32,
        /// Commands running in the light lane, beside the heavy ones.
        running_light: u32,
        /// Active admission limits.
        limits: CommandLimits,
    },
    /// Project memory records or the code map changed.
    MemoryChanged {
        /// Project whose memory changed.
        project: ProjectId,
    },
    /// Embedding coverage of a project's search index moved forward.
    MemoryIndexProgress {
        /// Project being embedded.
        project: ProjectId,
        /// Chunks that already have a vector for the current model.
        embedded: u64,
        /// Chunks in the project's search index.
        total: u64,
    },
    /// Live agent sessions, the live-session cap or the start queue changed. Clients refetch
    /// the slot snapshot.
    SessionSlotsChanged,
    /// Device profile, budget, limits mode or background gate changed.
    ResourcesChanged {
        /// Snapshot after the change.
        view: crate::ports::ResourceView,
    },
    /// Device-wide semantic-search switch or embedding-model state changed.
    SemanticSearchChanged {
        /// Switch, embedder and model snapshot after the change.
        status: crate::services::SemanticSearchStatus,
    },
    /// The cached storage report for a project changed (scan, cleanup or approval request).
    StorageChanged {
        /// Project whose storage zone changed.
        project: ProjectId,
    },
    /// The overlapping active-task pairs for a project changed.
    OverlapsChanged {
        /// Project whose overlaps changed.
        project: ProjectId,
    },
    /// The built-in plan of a project changed. Clients refetch overview and layout.
    PlanChanged {
        /// Project whose plan changed.
        project: ProjectId,
    },
    /// Project rules changed (propose, approve, edit, retire or confirm).
    RulesChanged {
        /// Project whose rules changed.
        project: ProjectId,
    },
    /// A work report was stored.
    ReportCreated {
        /// Stored report.
        report: Report,
    },
    /// A project-feed line was appended.
    FeedAppended {
        /// Appended feed entry.
        entry: FeedEntry,
    },
    /// Autonomy policy or run state changed. Clients refetch with `GetAutonomy`.
    AutonomyChanged {
        /// Project whose autonomy changed.
        project: ProjectId,
    },
    /// Secret metadata changed. Clients refetch secrets; values are never included.
    SecretsChanged {
        /// Project whose secrets changed.
        project: ProjectId,
    },
    /// A secret was injected into a command. The event never carries the value.
    SecretUsed {
        /// Project that owns the secret.
        project: ProjectId,
        /// Secret that was injected.
        secret: SecretId,
    },
    /// A settings changeset was proposed, approved, rejected, retried or undone.
    ChangesetChanged {
        /// Project that owns the changeset.
        project: ProjectId,
        /// Changeset that changed.
        changeset: ChangesetId,
    },
    /// A coordinator question was filed, answered, escalated, expired or cancelled.
    QuestionChanged {
        /// Project that owns the question.
        project: ProjectId,
        /// Question that changed.
        question: QuestionId,
    },
    /// Questions that did not wait for the user before now do: one call, one notice.
    /// Not sent to clients; [`Self::QuestionChanged`] tells them what changed.
    QuestionsForUser {
        /// Project that owns the questions.
        project: ProjectId,
        /// Agent that put them before the user, or asked the escalated one.
        agent: AgentId,
        /// First of them.
        first: QuestionId,
        /// How many there are.
        count: u32,
    },
    /// Project MCP servers changed. Clients refetch the server list.
    ToolingChanged {
        /// Project whose tooling changed.
        project: ProjectId,
    },
    /// Token usage for a project changed. Clients refetch the usage summary.
    UsageChanged {
        /// Project whose ledger changed.
        project: ProjectId,
    },
    /// A standing token budget crossed Warning or Exceeded.
    UsageBudget {
        /// Project the announcement belongs to.
        project: ProjectId,
        /// Budget status at the crossing.
        status: BudgetStatus,
    },
    /// A task review record changed.
    TaskReviewChanged {
        /// Project the review belongs to.
        project: ProjectId,
        /// Task whose review changed.
        task: TaskId,
    },
    /// A merge-queue entry changed.
    MergeQueueChanged {
        /// Project the entry belongs to.
        project: ProjectId,
        /// Entry after the step change.
        entry: MergeEntry,
    },
    /// A paired device was revoked; its live sessions must close.
    RemoteClientRevoked(ClientKey),
    /// Paired devices or a permission changed.
    RemoteClientsChanged,
    /// A forge link (issue, pull request, review thread or CI failure) changed.
    ForgeChanged(ForgeLink),
    /// The running project export moved forward (published for UI clients).
    ExportProgress {
        /// Project being written.
        project: ProjectId,
        /// Its name.
        name: String,
        /// 1-based position of the project in this export.
        index: u32,
        /// Projects in this export.
        total: u32,
        /// Entity file being written.
        entity: String,
        /// Rows written so far in that file.
        rows: u64,
        /// Bytes of the output file so far.
        bytes: u64,
    },
    /// The running project import finished another project.
    ImportProgress {
        /// Projects finished so far.
        done: u32,
        /// Projects that will be written.
        total: u32,
    },
    /// The servers detected for an agent changed.
    PreviewServersChanged {
        /// Agent whose list changed.
        agent: AgentId,
        /// Its servers after the change (stopped ones included).
        servers: Vec<crate::PreviewServer>,
    },
    /// A notice for the user was raised. Never carries prompts, code, paths or secrets.
    NoticeRaised(crate::Notice),
    /// Made by an [`EventStream`], never published: the reader fell behind the bus and
    /// `missed` events were dropped before it saw them. Whatever it keeps from events may be
    /// stale, so it reads that data again.
    EventsMissed {
        /// How many events were dropped.
        missed: u64,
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

/// Tokio broadcast bus that waits for events (UI push loop and integration tests).
pub struct BroadcastEventBus {
    tx: broadcast::Sender<AppEvent>,
}

impl BroadcastEventBus {
    /// Creates a bus with the given channel capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { tx }
    }

    /// Shared handle for composition roots.
    #[must_use]
    pub fn shared(capacity: usize) -> Arc<dyn EventBus> {
        Arc::new(Self::new(capacity))
    }
}

impl Default for BroadcastEventBus {
    fn default() -> Self {
        Self::new(256)
    }
}

impl EventBus for BroadcastEventBus {
    fn publish(&self, event: AppEvent) {
        let _ = self.tx.send(event);
    }

    fn subscribe(&self) -> Box<dyn EventStream> {
        Box::new(BroadcastEventStream {
            rx: self.tx.subscribe(),
        })
    }
}

struct BroadcastEventStream {
    rx: broadcast::Receiver<AppEvent>,
}

#[async_trait::async_trait]
impl EventStream for BroadcastEventStream {
    async fn next(&mut self) -> Option<AppEvent> {
        match self.rx.recv().await {
            Ok(event) => Some(event),
            Err(broadcast::error::RecvError::Closed) => None,
            Err(broadcast::error::RecvError::Lagged(missed)) => {
                // The reader fell behind a burst; those events are gone for good. Tell it, so
                // what it keeps from events can be read again.
                tracing::warn!(missed, "event stream lagged and skipped events");
                Some(AppEvent::EventsMissed { missed })
            }
        }
    }
}
