//! Server-pushed events on the wire.

use crate::dto::{
    Agent, AgentEvent, BudgetStatusDto, CommandLimits, CommandRun, FeedEntryDto, ForgeLinkDto,
    InstallProgress, MergeEntryDto, Message, NoticeDto, PermissionRequest, Project,
    ProviderSetupStatus, ReportDto, ResourceView, SemanticSearchStatus, SystemLoad, Task,
    UpdateStatus,
};
use crate::ids::{AgentId, ChangesetId, ProjectId, QuestionId, TaskId};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Push notification delivered to authenticated UI connections.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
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
    /// A timeline event was appended for an agent.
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
    /// A mailbox message was created or updated.
    MessageSaved {
        /// Saved message.
        message: Message,
    },
    /// A permission request was created or updated.
    PermissionSaved {
        /// Saved permission request.
        request: PermissionRequest,
    },
    /// This connection fell behind and events were dropped before they reached it. Whatever
    /// the client keeps from events (agents, tasks, commands, questions, the feed…) may be
    /// stale: it reads that data again.
    Resync {
        /// How many events were dropped; 0 when the sender does not say.
        #[serde(default)]
        missed: u64,
    },
    /// A provider's setup snapshot changed. The status never includes an API key.
    ProviderStateChanged {
        /// Snapshot after the change.
        status: ProviderSetupStatus,
    },
    /// Progress of an in-flight app-managed install (throttled).
    ProviderInstallProgress {
        /// Provider being installed.
        provider: String,
        /// Latest progress sample.
        progress: InstallProgress,
    },
    /// The stored model catalog for a provider changed.
    ProviderModelsChanged {
        /// Provider whose catalog was refreshed.
        provider: String,
    },
    /// An agent's queued prompts changed (queued, edited, removed or sent).
    PromptQueueChanged {
        /// Agent whose queue changed.
        agent: AgentId,
        /// The whole queue after the change, oldest first.
        prompts: Vec<crate::dto::QueuedPromptDto>,
    },
    /// The stored account-usage snapshot for a provider changed. Clients refetch with
    /// [`Command::ListAccountUsage`](crate::Command::ListAccountUsage).
    AccountUsageChanged {
        /// Provider whose snapshot changed.
        provider: String,
    },
    /// Model defaults or role overrides changed. `None`: global defaults; `Some`: that project's
    /// defaults or role overrides. Clients refetch with `GetModelSettings`.
    ModelSettingsChanged {
        /// Project whose settings changed, or omitted for global defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
    },
    /// A command run was created or its status/progress changed.
    CommandSaved {
        /// Command run snapshot after the change.
        run: CommandRun,
    },
    /// Live agent sessions, the cap or the start queue changed. Clients refetch with
    /// [`Command::GetSessionSlots`](crate::Command::GetSessionSlots).
    SessionSlotsChanged,
    /// System load sample while commands are queued/running.
    SystemLoad {
        /// Latest load sample.
        load: SystemLoad,
        /// Currently running heavy commands.
        running_heavy: u32,
        /// Commands running in the light lane; absent when there is none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        running_light: Option<u32>,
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
    /// Device profile, budget, limits mode or background gate changed.
    ResourcesChanged {
        /// Snapshot after the change.
        view: ResourceView,
    },
    /// Device-wide semantic-search switch or embedding-model state changed.
    SemanticSearchChanged {
        /// Switch, embedder and model snapshot after the change.
        status: SemanticSearchStatus,
    },
    /// Cached storage report for a project changed. Clients refetch with `GetStorage`.
    StorageChanged {
        /// Project whose zone changed.
        project_id: ProjectId,
    },
    /// Overlapping active-task pairs changed. Clients refetch with `GetOverlaps`.
    OverlapsChanged {
        /// Project whose overlaps changed.
        project_id: ProjectId,
    },
    /// The servers detected for an agent changed.
    PreviewServersChanged {
        /// Agent whose list changed.
        agent: AgentId,
        /// Its servers after the change (stopped ones included).
        servers: Vec<crate::dto::PreviewServerDto>,
    },
    /// Built-in plan changed. Clients refetch overview and layout.
    PlanChanged {
        /// Project whose plan changed.
        project: ProjectId,
    },
    /// Project rules changed. Clients refetch the rules list.
    RulesChanged {
        /// Project whose rules changed.
        project_id: ProjectId,
    },
    /// A project-feed line was appended.
    FeedAppended {
        /// Appended feed entry.
        entry: FeedEntryDto,
    },
    /// A work report was stored.
    ReportCreated {
        /// Stored report.
        report: ReportDto,
    },
    /// Autonomy policy or run state changed. Clients refetch with `GetAutonomy`.
    AutonomyChanged {
        /// Project whose autonomy changed.
        project: ProjectId,
    },
    /// Secret metadata changed. Clients refetch secrets; values are never included.
    SecretsChanged {
        /// Project whose secrets changed.
        project_id: ProjectId,
    },
    /// A secret was injected. Clients refetch audit rows; values are never included.
    SecretUsed {
        /// Project that owns the secret.
        project: ProjectId,
    },
    /// A settings changeset changed. Clients refetch the changeset.
    ChangesetChanged {
        /// Project that owns the changeset.
        project: ProjectId,
        /// Changeset that changed.
        changeset: ChangesetId,
    },
    /// A coordinator question changed. Clients refetch the question.
    QuestionChanged {
        /// Project that owns the question.
        project: ProjectId,
        /// Question that changed.
        question: QuestionId,
    },
    /// Project MCP servers changed. Clients refetch the server list.
    ToolingChanged {
        /// Project whose tooling changed.
        project: ProjectId,
    },
    /// Token usage ledger changed. Clients refetch with `GetUsageSummary`.
    UsageChanged {
        /// Project whose ledger changed.
        project: ProjectId,
    },
    /// A standing budget crossed Warning or Exceeded.
    UsageBudget {
        /// Project the announcement belongs to.
        project: ProjectId,
        /// Budget status at the crossing.
        status: BudgetStatusDto,
    },
    /// A task review record changed.
    TaskReviewChanged {
        /// Project the review belongs to.
        project: ProjectId,
        /// Task whose review changed.
        task: TaskId,
    },
    /// A merge-queue entry changed. Clients update the Review tab from `entry`.
    MergeQueueChanged {
        /// Project the entry belongs to.
        project: ProjectId,
        /// Entry after the step change.
        entry: MergeEntryDto,
    },
    /// A forge link changed (pull request, CI, fix-task link or block). Clients update from `link`.
    ForgeChanged {
        /// Project the link belongs to.
        project: ProjectId,
        /// Link after the change.
        link: ForgeLinkDto,
    },
    /// Rows or bytes of the running export moved forward (throttled by the writer).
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
    /// A move on this device (as its source) changed step or progress.
    ProjectMoveChanged {
        /// Move after the change.
        job: crate::dto::MoveJobDto,
    },
    /// The running import finished another project.
    ImportProgress {
        /// Projects finished so far.
        done: u32,
        /// Projects that will be written.
        total: u32,
    },
    /// A notice for the user was raised; apps show it as an OS notification.
    NoticeRaised(NoticeDto),
    /// The daemon update status changed (check, download, drain, apply or settings).
    UpdateStateChanged(UpdateStatus),
}
