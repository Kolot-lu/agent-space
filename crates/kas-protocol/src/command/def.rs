//! Wire [`Command`] request body.

use super::{NewAgent, SensitiveString};
use crate::dto::{
    AgentKind, ArchiveOptions, AutonomyPolicy, BudgetInputDto, ChangeKindDto, CommandLimits,
    DevicePermission, DownloadSource, Estimate, ForgeSettingsDto, ImportChoice, IsolationMode,
    McpServerWriteDto, MemoryKind, MergeCheckDto, ModelChoice, ModelDefaults, MoveDevice, MoveMode,
    MoveProviderNeed, MoveRepoTarget, NoticeKindDto, PermissionMode, PlanEdge, PlanNodeInput,
    PlanPhaseInput, ProjectIconInput, RecordStatus, RoleFilterDto, RuleCheck, RuleFileFormat,
    RuleInput, RuleScope, SaveAsDto, SearchKind, SecretScopeDto, SettingsSectionDto, SkillInputDto,
    StatsWindowDto, TaskLinkKind, TemplateSourceDto, UpdateSettings, UsageGroupDto, UsageWindowDto,
};
use crate::ids::{
    AgentId, AttachmentId, BudgetId, ChangesetId, CommandId, DownloadId, FeedEntryId,
    MemoryRecordId, MergeEntryId, MoveId, PermissionRequestId, PhaseId, PlanNodeId, ProjectId,
    QuestionId, QueuedPromptId, RepoId, SecretId, TaskId, UploadId,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Request body inside a client `request` frame.
///
/// Each variant documents the [`CommandOutput`](crate::CommandOutput) variant returned on success.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum Command {
    /// Lists all projects. Returns [`CommandOutput::Projects`](crate::CommandOutput::Projects).
    ListProjects,
    /// Creates a project. Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    CreateProject {
        /// Display name.
        name: String,
        /// Filesystem path for the project root.
        path: String,
        /// Optional short description.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        description: Option<String>,
        /// Optional icon; defaults to monogram.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        icon: Option<ProjectIconInput>,
    },
    /// Scans a folder without creating a project.
    /// Returns [`CommandOutput::FolderScan`](crate::CommandOutput::FolderScan).
    InspectFolder {
        /// Filesystem path to inspect.
        path: String,
    },
    /// Re-scans an existing project's folder for repos.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    RescanProject {
        /// Project to rescan.
        id: ProjectId,
    },
    /// Sets the project's isolation mode.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetProjectIsolation {
        /// Project to update.
        id: ProjectId,
        /// New isolation mode.
        isolation: IsolationMode,
    },
    /// Creates the first commit in a project repository.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    CreateFirstCommit {
        /// Project that owns the repository.
        id: ProjectId,
        /// Repository to commit.
        repo: RepoId,
    },
    /// Replaces the roles of a project repository.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetRepoRoles {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository whose roles change.
        repo: RepoId,
        /// Requested roles.
        roles: Vec<String>,
    },
    /// Sets one role's access (write, read, none) to a project repository.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetRepoAccess {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository whose access changes.
        repo: RepoId,
        /// Role whose access changes.
        role: String,
        /// Requested access.
        access: crate::dto::RepoAccess,
    },
    /// Forgets the access chosen for one role, so the default applies again.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    ResetRepoAccess {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository whose access is reset.
        repo: RepoId,
        /// Role whose access is reset.
        role: String,
    },
    /// Makes a repository the project's primary repo.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetPrimaryRepo {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository that becomes primary.
        repo: RepoId,
    },
    /// Adds a git repository that may live outside the project root. UI-only.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    AddRepo {
        /// Project that owns the repository.
        project: ProjectId,
        /// Absolute folder of the git working copy.
        path: String,
    },
    /// Removes a repository from the project without deleting files. UI-only.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    RemoveRepo {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository to remove.
        repo: RepoId,
    },
    /// Dirty file count and ahead/behind versus the last fetch. UI-only.
    /// Returns [`CommandOutput::RepoStatuses`](crate::CommandOutput::RepoStatuses).
    GetRepoStatus {
        /// Project whose repositories to inspect.
        project: ProjectId,
    },
    /// Tracked files of the project's primary repository that match a query, best match first.
    /// UI-only. Returns [`CommandOutput::RepoFiles`](crate::CommandOutput::RepoFiles).
    ListRepoFiles {
        /// Project whose primary repository to search.
        project: ProjectId,
        /// Case-insensitive text matched against paths; empty or absent lists files in path order.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<String>,
        /// Maximum number of paths to return; the daemon caps it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// Updates project name, description, icon and/or storage-zone path.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    /// `description: null` clears the description; `storage_path: null` clears the override.
    /// Omitted fields are unchanged.
    UpdateProject {
        /// Project to update.
        id: ProjectId,
        /// New display name.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        name: Option<String>,
        /// New description, or `null` to clear.
        #[allow(clippy::option_option)]
        #[serde(
            default,
            deserialize_with = "crate::serde_opt::deserialize_optional_nullable",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional, type = "string | null")]
        description: Option<Option<String>>,
        /// New icon (monogram or emoji).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        icon: Option<ProjectIconInput>,
        /// Absolute storage-zone path, or `null` to clear the override.
        #[allow(clippy::option_option)]
        #[serde(
            default,
            deserialize_with = "crate::serde_opt::deserialize_optional_nullable",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional, type = "string | null")]
        storage_path: Option<Option<String>>,
    },
    /// Sets the project icon from a local PNG/JPEG path.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetProjectIconImage {
        /// Project to update.
        id: ProjectId,
        /// Absolute path to a PNG or JPEG file (≤ 5 MB).
        path: String,
    },
    /// Reads the project icon image as PNG bytes.
    /// Returns [`CommandOutput::ProjectIcon`](crate::CommandOutput::ProjectIcon).
    GetProjectIcon {
        /// Project whose icon to read.
        id: ProjectId,
    },
    /// Restores the last coordinator identity edit.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    UndoProjectIdentity {
        /// Project to restore.
        id: ProjectId,
    },
    /// Turns coordinator identity editing on or off.
    /// Returns [`CommandOutput::Project`](crate::CommandOutput::Project).
    SetProjectCoordinatorEdits {
        /// Project to update.
        id: ProjectId,
        /// Whether the coordinator may edit name, description and icon.
        enabled: bool,
    },
    /// Deletes a project. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DeleteProject {
        /// Project to delete.
        project: ProjectId,
    },
    /// Lists agents in a project. Returns [`CommandOutput::Agents`](crate::CommandOutput::Agents).
    ListAgents {
        /// Project whose agents to list.
        project: ProjectId,
        /// Also list removed agents, for the names of past ones; they have `removed_at`.
        #[serde(default)]
        #[ts(as = "Option<bool>")]
        #[ts(optional)]
        include_removed: bool,
    },
    /// Spawns an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SpawnAgent {
        /// Project that owns the agent.
        project: ProjectId,
        /// Spawn parameters.
        agent: NewAgent,
    },
    /// Sends text input to an agent; an asleep agent wakes first.
    /// Returns [`CommandOutput::PromptDelivery`](crate::CommandOutput::PromptDelivery).
    SendInput {
        /// Target agent.
        agent: AgentId,
        /// Input text.
        text: String,
        /// Attachment ids to send with the message. Omitted JSON is treated as empty.
        #[serde(default)]
        #[ts(as = "Option<Vec<AttachmentId>>")]
        #[ts(optional)]
        attachments: Vec<AttachmentId>,
    },
    /// Pauses an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    PauseAgent {
        /// Agent to pause.
        agent: AgentId,
    },
    /// Resumes a paused agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    ResumeAgent {
        /// Agent to resume.
        agent: AgentId,
    },
    /// Stops an agent. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    StopAgent {
        /// Agent to stop.
        agent: AgentId,
    },
    /// Removes an agent that is not working; its history stays and no checkout is deleted.
    /// With unsaved work or running commands and no `confirm` it only lists them.
    /// Returns [`CommandOutput::AgentRemoval`](crate::CommandOutput::AgentRemoval).
    RemoveAgent {
        /// Agent to remove.
        agent: AgentId,
        /// Remove although the agent holds unsaved work or runs commands.
        #[serde(default)]
        #[ts(as = "Option<bool>")]
        #[ts(optional)]
        confirm: bool,
    },
    /// Closes an idle agent's session; it keeps its history and wakes on the next message.
    /// Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SleepAgent {
        /// Agent to put to sleep.
        agent: AgentId,
    },
    /// Starts an asleep agent's session without a prompt (queued when the cap is full). UI-only.
    /// Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    WakeAgent {
        /// Agent to wake.
        agent: AgentId,
    },
    /// Starts a queued agent now, over the live-session cap. UI-only.
    /// Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    StartQueuedNow {
        /// Queued agent.
        agent: AgentId,
    },
    /// Lists the prompts waiting for the agent's running turn to end, oldest first.
    /// Returns [`CommandOutput::QueuedPrompts`](crate::CommandOutput::QueuedPrompts).
    ListQueuedPrompts {
        /// Agent whose queue to list.
        agent: AgentId,
    },
    /// Replaces the text of a queued prompt that has not been sent yet.
    /// Returns [`CommandOutput::QueuedPrompt`](crate::CommandOutput::QueuedPrompt).
    UpdateQueuedPrompt {
        /// Queued prompt.
        prompt: QueuedPromptId,
        /// New text.
        text: String,
    },
    /// Removes one queued prompt. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RemoveQueuedPrompt {
        /// Queued prompt.
        prompt: QueuedPromptId,
    },
    /// Removes every queued prompt of an agent.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    ClearPromptQueue {
        /// Agent whose queue to clear.
        agent: AgentId,
    },
    /// Sends the queued prompts now, joined into one prompt (after Stop, when the agent is
    /// idle). Returns [`CommandOutput::PromptDelivery`](crate::CommandOutput::PromptDelivery).
    SendQueuedNow {
        /// Agent whose queue to send.
        agent: AgentId,
    },
    /// Tails agent events with `seq > after_seq`, ascending.
    /// Returns [`CommandOutput::AgentEvents`](crate::CommandOutput::AgentEvents).
    TailEvents {
        /// Agent whose timeline to read.
        agent: AgentId,
        /// Return events with sequence greater than this value.
        after_seq: u64,
        /// Maximum number of events to return.
        limit: u32,
    },
    /// Changes an agent's permission mode. Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SetPermissionMode {
        /// Agent whose mode to change.
        agent: AgentId,
        /// New permission handling mode.
        mode: PermissionMode,
    },
    /// Switches an agent's model and optionally its reasoning effort, live when it runs.
    /// Returns [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    SetAgentModel {
        /// Agent whose model to change.
        agent: AgentId,
        /// New model id within the agent's provider.
        model: String,
        /// Reasoning effort to use with the model; omit for the provider's default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reasoning_effort: Option<String>,
    },
    /// Sends text to the project coordinator.
    /// Returns [`CommandOutput::PromptDelivery`](crate::CommandOutput::PromptDelivery).
    SendToCoordinator {
        /// Project whose coordinator receives the text.
        project: ProjectId,
        /// Message text.
        text: String,
        /// Mode for the coordinator if this message starts it; ignored when it already exists
        /// (use `SetPermissionMode` for that). Defaults to `manual`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        permission_mode: Option<PermissionMode>,
    },
    /// Lists tasks in a project. Returns [`CommandOutput::Tasks`](crate::CommandOutput::Tasks).
    ListTasks {
        /// Project whose tasks to list.
        project: ProjectId,
    },
    /// Reads the notification event switches of this daemon.
    /// Returns [`CommandOutput::NotifySettings`](crate::CommandOutput::NotifySettings).
    GetNotifySettings,
    /// Switches one notification event kind on or off for this daemon.
    /// Returns [`CommandOutput::NotifySettings`](crate::CommandOutput::NotifySettings).
    SetNotifyEvent {
        /// Event kind to switch.
        kind: NoticeKindDto,
        /// Whether it notifies.
        enabled: bool,
    },
    /// Current overlapping active-task pairs in a project.
    /// Returns [`CommandOutput::Overlaps`](crate::CommandOutput::Overlaps).
    GetOverlaps {
        /// Project whose overlaps to list.
        project_id: ProjectId,
    },
    /// Servers an agent's processes are listening on, after a fresh scan.
    /// Returns [`CommandOutput::PreviewServers`](crate::CommandOutput::PreviewServers).
    ListPreviewServers {
        /// Agent whose servers to list.
        agent: AgentId,
    },
    /// Starts or stops this client's watch of an agent's preview (faster scans while watched).
    /// Changes arrive as [`Event::PreviewServersChanged`](crate::Event::PreviewServersChanged).
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    WatchPreview {
        /// Agent whose preview to watch.
        agent: AgentId,
        /// `true` to watch, `false` to stop.
        on: bool,
    },
    /// Takes a PNG screenshot of a live server of an agent and stores it as an attachment.
    /// Returns [`CommandOutput::Attachment`](crate::CommandOutput::Attachment).
    CapturePreviewScreenshot {
        /// Agent that owns the server.
        agent: AgentId,
        /// Port of the server.
        port: u16,
        /// Page path starting with `/`; `/` when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        path: Option<String>,
        /// Window width in pixels (320 to 3840); 1440 when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        width: Option<u32>,
        /// Window height in pixels (240 to 2160); 900 when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        height: Option<u32>,
        /// Page time to wait before the shot in milliseconds; 1500 when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        wait_ms: Option<u32>,
    },
    /// The latest screenshots of an agent's servers, newest first.
    /// Returns [`CommandOutput::Attachments`](crate::CommandOutput::Attachments).
    ListPreviewScreenshots {
        /// Agent whose screenshots to list.
        agent: AgentId,
        /// Maximum number of screenshots.
        limit: u32,
    },
    /// Reads the Preview settings.
    /// Returns [`CommandOutput::PreviewSettings`](crate::CommandOutput::PreviewSettings).
    GetPreviewSettings,
    /// Sets the Preview settings; an empty or missing browser path clears the override.
    /// Returns [`CommandOutput::PreviewSettings`](crate::CommandOutput::PreviewSettings).
    SetPreviewSettings {
        /// Path of the Chrome, Chromium or Edge binary to use for screenshots.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        browser_path: Option<String>,
    },
    /// Lists merge-queue entries for a project.
    /// Returns [`CommandOutput::MergeQueue`](crate::CommandOutput::MergeQueue).
    GetMergeQueue {
        /// Project whose queue to list.
        project: ProjectId,
    },
    /// Cancels active and blocked merge-queue entries of a task.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    CancelMerge {
        /// Task whose queue entries to cancel.
        task: TaskId,
    },
    /// Retries a blocked merge-queue entry.
    /// Returns [`CommandOutput::MergeEntry`](crate::CommandOutput::MergeEntry).
    RetryMerge {
        /// Entry to retry.
        entry: MergeEntryId,
    },
    /// Replaces a repository's merge checks.
    /// Returns [`CommandOutput::Repo`](crate::CommandOutput::Repo).
    SetMergeChecks {
        /// Project that owns the repository.
        project: ProjectId,
        /// Repository whose checks change.
        repo: RepoId,
        /// Replacement check list.
        checks: Vec<MergeCheckDto>,
    },
    /// Forge settings, repository mapping and links of a project.
    /// Returns [`CommandOutput::Forge`](crate::CommandOutput::Forge).
    GetForge {
        /// Project to read.
        project: ProjectId,
    },
    /// Replaces a project's forge settings; a new connection is verified first.
    /// Returns [`CommandOutput::Forge`](crate::CommandOutput::Forge).
    SetForge {
        /// Project to change.
        project: ProjectId,
        /// Replacement settings.
        settings: ForgeSettingsDto,
    },
    /// Asks the forge who the stored token belongs to and which scopes it has.
    /// Returns [`CommandOutput::ForgeAccount`](crate::CommandOutput::ForgeAccount).
    VerifyForge {
        /// Connected project.
        project: ProjectId,
    },
    /// Removes the connection and stops polling; links stay.
    /// Returns [`CommandOutput::Forge`](crate::CommandOutput::Forge).
    DisconnectForge {
        /// Project to disconnect.
        project: ProjectId,
    },
    /// Runs one forge poll cycle now.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SyncForgeNow {
        /// Connected project.
        project: ProjectId,
    },
    /// Branch review snapshot for a task in Review.
    /// Returns [`CommandOutput::TaskReview`](crate::CommandOutput::TaskReview).
    GetTaskReview {
        /// Task to review.
        task: TaskId,
    },
    /// Approves a task in Review (and merges when the assignee has a worktree).
    /// Returns [`CommandOutput::ApproveOutcome`](crate::CommandOutput::ApproveOutcome).
    ApproveTask {
        /// Task to approve.
        task: TaskId,
    },
    /// Sends a task in Review back with a comment.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    SendBackTask {
        /// Task to send back.
        task: TaskId,
        /// Review comment (1..=4000 characters after trim).
        comment: String,
    },
    /// Adds a decision to a task that is not done.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    AddTaskDecision {
        /// Task it is about.
        task: TaskId,
        /// What was decided (1 to 1000 characters).
        text: String,
    },
    /// Removes a task's decision.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    RemoveTaskDecision {
        /// Task it is about.
        task: TaskId,
        /// Position in the task's decisions, counted from 1.
        number: u32,
    },
    /// Links two tasks of one project, or removes the link.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task) with `task`.
    LinkTasks {
        /// Task the link reads from.
        task: TaskId,
        /// The task it points to.
        other: TaskId,
        /// How they relate.
        kind: TaskLinkKind,
        /// Removes the link instead of adding it.
        #[serde(default)]
        remove: bool,
    },
    /// Changes a task's title, description or both. A field that is left out stays.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    EditTask {
        /// Task to change.
        task: TaskId,
        /// New title.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        title: Option<String>,
        /// New description.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        description: Option<String>,
    },
    /// Cancels a task that is not done. Nothing of it is merged.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    CancelTask {
        /// Task to cancel.
        task: TaskId,
        /// Why, up to 500 characters; shown to the assignee.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// Brings a cancelled task back as not started, without an assignee.
    /// Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    ReopenTask {
        /// Task to bring back.
        task: TaskId,
    },
    /// Loads the assembled timeline of one task.
    /// Returns [`CommandOutput::TaskTimeline`](crate::CommandOutput::TaskTimeline).
    GetTaskTimeline {
        /// Task whose timeline to load.
        task: TaskId,
    },
    /// Lists checkpoints for a task.
    /// Returns [`CommandOutput::TaskCheckpoints`](crate::CommandOutput::TaskCheckpoints).
    ListCheckpoints {
        /// Task whose checkpoints to list.
        task: TaskId,
    },
    /// Creates a manual checkpoint.
    /// Returns [`CommandOutput::Checkpoint`](crate::CommandOutput::Checkpoint).
    CreateCheckpoint {
        /// Task to snapshot.
        task: TaskId,
        /// Checkpoint label (1..=200 characters after trim).
        label: String,
    },
    /// Diff of a checkpoint against the current worktree.
    /// Returns [`CommandOutput::FileChanges`](crate::CommandOutput::FileChanges).
    CheckpointDiff {
        /// Task id.
        task: TaskId,
        /// Checkpoint number.
        number: u32,
    },
    /// Rolls a task worktree back to a checkpoint.
    /// Returns [`CommandOutput::RollbackOutcome`](crate::CommandOutput::RollbackOutcome).
    RollbackCheckpoint {
        /// Task to roll back.
        task: TaskId,
        /// Checkpoint number.
        number: u32,
    },
    /// Lists messages newest first. Returns [`CommandOutput::Messages`](crate::CommandOutput::Messages).
    ListMessages {
        /// Project whose mailbox to read.
        project: ProjectId,
        /// Maximum number of messages.
        limit: u32,
    },
    /// Lists pending permission requests.
    /// Returns [`CommandOutput::Permissions`](crate::CommandOutput::Permissions).
    ListPendingPermissions {
        /// Project whose pending permissions to list.
        project: ProjectId,
    },
    /// Answers a permission request. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    AnswerPermission {
        /// Permission request to answer.
        request: PermissionRequestId,
        /// Chosen option id.
        option_id: String,
    },
    /// Runs doctor checks. Returns [`CommandOutput::Doctor`](crate::CommandOutput::Doctor).
    Doctor,
    /// Lists registered providers. Returns [`CommandOutput::Providers`](crate::CommandOutput::Providers).
    ListProviders,
    /// Lists models for a provider. Returns [`CommandOutput::Models`](crate::CommandOutput::Models).
    ListModels {
        /// Provider id whose catalog to return.
        provider: String,
    },
    /// Refreshes the model catalog from the provider. Returns
    /// [`CommandOutput::Models`](crate::CommandOutput::Models).
    RefreshModels {
        /// Provider id whose catalog to refresh.
        provider: String,
    },
    /// Reads model settings. Returns [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings).
    GetModelSettings {
        /// When set, includes project defaults, roles and last used for that project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
    },
    /// Sets global model defaults. Returns [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings)
    /// (global view, `project: None`).
    SetGlobalModels {
        /// New global coordinator/worker defaults.
        defaults: ModelDefaults,
    },
    /// Sets or clears project model defaults. Returns
    /// [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings) for that project.
    SetProjectModels {
        /// Project whose defaults to change.
        project: ProjectId,
        /// New defaults, or `None` to clear.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        defaults: Option<ModelDefaults>,
    },
    /// Sets or clears a role model override. Returns
    /// [`CommandOutput::ModelSettings`](crate::CommandOutput::ModelSettings) for that project.
    SetRoleModel {
        /// Project that owns the role.
        project: ProjectId,
        /// Role name.
        role: String,
        /// New override, or `None` to clear.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        model: Option<ModelChoice>,
    },
    /// Resolves the effective model for a spawn. Returns [`CommandOutput::Model`](crate::CommandOutput::Model).
    ResolveModel {
        /// Project scope for resolution.
        project: ProjectId,
        /// Role used in the cascade.
        role: String,
        /// Coordinator vs worker picks which project/global field applies.
        kind: AgentKind,
    },
    /// Lists setup status for available providers.
    /// Returns [`CommandOutput::ProviderStatuses`](crate::CommandOutput::ProviderStatuses).
    ProviderStatuses,
    /// Setup status for one provider.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderStatus {
        /// Provider id.
        provider: String,
    },
    /// Records `path` as the binary to launch for `provider`.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderUseBinary {
        /// Provider id.
        provider: String,
        /// Filesystem path of the chosen binary.
        path: String,
    },
    /// Stores an API key. The key is not echoed in the response or in events.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSetApiKey {
        /// Provider id.
        provider: String,
        /// API key. Redacted in `Debug`.
        key: SensitiveString,
    },
    /// Removes the stored API key.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderClearApiKey {
        /// Provider id.
        provider: String,
    },
    /// Starts an app-managed install for `provider`.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderInstall {
        /// Provider id.
        provider: String,
    },
    /// Cancels an in-flight app-managed install.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderCancelInstall {
        /// Provider id.
        provider: String,
    },
    /// Installs the latest version, replacing any previous app-managed copy.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderUpdate {
        /// Provider id.
        provider: String,
    },
    /// Removes app-managed install directories for `provider`.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderRemove {
        /// Provider id.
        provider: String,
    },
    /// Starts a browser sign-in for `provider`.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSignIn {
        /// Provider id.
        provider: String,
    },
    /// Re-opens the login URL for an in-flight sign-in.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSignInReopen {
        /// Provider id.
        provider: String,
    },
    /// Cancels an in-flight sign-in.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSignInCancel {
        /// Provider id.
        provider: String,
    },
    /// Forgets credentials KAS holds for `provider` (API key). Does not run CLI logout.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSignOut {
        /// Provider id.
        provider: String,
    },
    /// Runs the provider CLI logout, then re-reads status.
    /// Returns [`CommandOutput::ProviderStatus`](crate::CommandOutput::ProviderStatus).
    ProviderSignOutEverywhere {
        /// Provider id.
        provider: String,
    },
    /// Asks the daemon to shut down gracefully after the response is sent.
    ///
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done) when accepted.
    /// Without `force` it fails with [`ErrorCode::Busy`](crate::ErrorCode::Busy) while any work
    /// is pending (see [`Command::GetPendingWork`]).
    Shutdown {
        /// Stop the working agents first (their sessions close cleanly), then shut down.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>")]
        #[ts(optional)]
        force: bool,
    },
    /// Counts the work a shutdown would stop or lose. UI-only.
    /// Returns [`CommandOutput::PendingWork`](crate::CommandOutput::PendingWork).
    GetPendingWork,
    /// Keeps an app-started daemon running while no app is connected (the user chose "keep
    /// running in the background"); `false` lets it exit on its own once idle. A new local UI
    /// connection clears it. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetKeepRunning {
        /// Whether to stay up without an app.
        keep_running: bool,
    },
    /// Lists command runs. Returns [`CommandOutput::Commands`](crate::CommandOutput::Commands).
    ListCommands {
        /// Restrict to one project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
        /// Restrict to one agent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        agent: Option<AgentId>,
        /// When true, include the last finished runs kept in memory.
        include_finished: bool,
    },
    /// Returns output lines for a command run.
    /// Returns [`CommandOutput::CommandLines`](crate::CommandOutput::CommandLines).
    GetCommandOutput {
        /// Command run id.
        id: CommandId,
        /// Maximum number of trailing lines (default 200).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        tail: Option<u32>,
    },
    /// Kills a running command. Returns [`CommandOutput::CommandRun`](crate::CommandOutput::CommandRun).
    KillCommand {
        /// Command run id.
        id: CommandId,
        /// Optional human-readable reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// Cancels a queued command.
    /// Returns [`CommandOutput::CommandRun`](crate::CommandOutput::CommandRun).
    CancelCommand {
        /// Command run id.
        id: CommandId,
    },
    /// Moves a queued command to the front of the heavy queue.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    MoveCommandToFront {
        /// Command run id.
        id: CommandId,
    },
    /// Replaces per-device command admission limits.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetCommandLimits {
        /// New admission limits.
        limits: CommandLimits,
    },
    /// Samples machine load and queue pressure.
    /// Returns [`CommandOutput::SystemLoad`](crate::CommandOutput::SystemLoad).
    GetSystemLoad,
    /// Preview of what Panic would stop. UI-only (not in MCP).
    /// Returns [`CommandOutput::PanicPreview`](crate::CommandOutput::PanicPreview).
    GetPanicPreview,
    /// Pauses every pausable agent and stops all agent-owned commands. UI-only (not in MCP).
    /// Returns [`CommandOutput::PanicReport`](crate::CommandOutput::PanicReport).
    Panic,
    /// Lists database backups. UI-only (device-wide data).
    /// Returns [`CommandOutput::BackupList`](crate::CommandOutput::BackupList).
    ListBackups,
    /// Creates a manual database backup. UI-only (device-wide data).
    /// Returns [`CommandOutput::BackupInfo`](crate::CommandOutput::BackupInfo).
    CreateBackup,
    /// Stages a backup for restore and requests a graceful restart. UI-only.
    /// Returns [`CommandOutput::RestoreOutcome`](crate::CommandOutput::RestoreOutcome).
    RestoreBackup {
        /// Exact backup file name.
        name: String,
    },
    /// Sets how many daily backups to keep (`1..=60`). UI-only.
    /// Returns [`CommandOutput::BackupKeepDaily`](crate::CommandOutput::BackupKeepDaily).
    SetBackupKeepDaily {
        /// Number of daily backups to retain.
        keep: u32,
    },
    /// Current daemon update status. UI-only.
    /// Returns [`CommandOutput::UpdateStatus`](crate::CommandOutput::UpdateStatus).
    GetUpdateStatus,
    /// Asks the release feed now. UI-only.
    /// Returns [`CommandOutput::UpdateStatus`](crate::CommandOutput::UpdateStatus).
    CheckForUpdate,
    /// Applies the ready update: drains agents, backs up, swaps and restarts the daemon.
    /// `version` must be the offered one. `force` pauses running agents instead of waiting.
    /// UI-only. Returns [`CommandOutput::UpdateStatus`](crate::CommandOutput::UpdateStatus).
    ApplyUpdate {
        /// The offered version.
        version: String,
        /// Pause running agents instead of waiting for their turns.
        force: bool,
    },
    /// Leaves the drain and returns to the ready state. UI-only.
    /// Returns [`CommandOutput::UpdateStatus`](crate::CommandOutput::UpdateStatus).
    CancelUpdate,
    /// Stores the update settings. UI-only.
    /// Returns [`CommandOutput::UpdateSettings`](crate::CommandOutput::UpdateSettings).
    SetUpdateSettings {
        /// New settings.
        settings: UpdateSettings,
    },
    /// Writes the chosen projects into a `.agentspace` file on the daemon machine, with
    /// `export_progress` events. One export runs at a time. UI-only.
    /// Returns [`CommandOutput::ExportReport`](crate::CommandOutput::ExportReport).
    ExportProjects {
        /// Projects to write; must not be empty.
        projects: Vec<ProjectId>,
        /// Optional sections.
        options: ArchiveOptions,
        /// Absolute output path; must not exist yet.
        path: String,
    },
    /// Stops the running export and removes its partial file. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    CancelExport,
    /// Reads an archive and returns what importing it would do. Writes nothing. UI-only.
    /// Returns [`CommandOutput::ArchivePreview`](crate::CommandOutput::ArchivePreview).
    InspectArchive {
        /// Absolute path of the archive on the daemon machine.
        path: String,
    },
    /// Imports an archive as chosen per project, after a database backup, with
    /// `import_progress` events. UI-only.
    /// Returns [`CommandOutput::ImportReport`](crate::CommandOutput::ImportReport).
    ImportArchive {
        /// Absolute path of the archive on the daemon machine.
        path: String,
        /// One decision per archived project; projects without one are skipped.
        choices: Vec<ImportChoice>,
    },
    /// Checks on the source whether `project` can move: busy work, uncommitted files, unpushed
    /// commits, repos without a remote. Changes nothing. UI-only; needs full access.
    /// Returns [`CommandOutput::MovePreflight`](crate::CommandOutput::MovePreflight).
    ProjectMovePreflight {
        /// Project to check.
        project: ProjectId,
    },
    /// Starts a move on the source: records it and writes the archive and the git bundles into
    /// the move's staging folder, with `project_move_changed` events. Fails while a preflight
    /// blocker holds. UI-only.
    /// Returns [`CommandOutput::MoveJob`](crate::CommandOutput::MoveJob).
    StartProjectMove {
        /// Project to move.
        project: ProjectId,
        /// Device the app moves it to.
        target: MoveDevice,
        /// Move, copy or move back.
        mode: MoveMode,
    },
    /// The open or last move of a project on the source, so the app can continue after a restart.
    /// Returns [`CommandOutput::ProjectMove`](crate::CommandOutput::ProjectMove).
    GetProjectMove {
        /// Project asked about.
        project: ProjectId,
    },
    /// Cancels an open move on the source and removes its staging folder; the project stays as it
    /// was. Repeating it is harmless. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    CancelProjectMove {
        /// Move to cancel.
        id: MoveId,
    },
    /// Ends a move on the source after the target confirmed the import: Move and Move back mark
    /// the project as moved; staging is removed. Repeating it is harmless. UI-only.
    /// Returns [`CommandOutput::MoveJob`](crate::CommandOutput::MoveJob).
    FinishProjectMove {
        /// Move to finish.
        id: MoveId,
        /// Project id on the target.
        target_project: ProjectId,
    },
    /// Clears the moved mark of a project on the device it returned to. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    ClearProjectMoved {
        /// Project whose mark is cleared.
        project: ProjectId,
    },
    /// Checks on the target whether it can take a project: disk, git access to each remote,
    /// providers and models, move format. Changes nothing. UI-only; needs full access.
    /// Returns [`CommandOutput::MoveTargetCheck`](crate::CommandOutput::MoveTargetCheck).
    ProjectMoveTargetCheck {
        /// Remotes to clone from.
        remotes: Vec<String>,
        /// Providers and models the project's agents use.
        providers: Vec<MoveProviderNeed>,
        /// Bytes the staged files and clones need.
        need_bytes: u64,
        /// Move format of the source.
        format_version: u32,
    },
    /// Starts or resumes an upload of one staged move file into the target's staging folder for
    /// `id`. No attachment is made and the 2 GB attachment cap does not apply. UI-only.
    /// Returns [`CommandOutput::Upload`](crate::CommandOutput::Upload).
    BeginMoveUpload {
        /// Move the file belongs to.
        id: MoveId,
        /// File name from the source's [`MoveFileDto`](crate::MoveFileDto).
        name: String,
        /// Total size in bytes.
        size: u64,
        /// Lowercase hex SHA-256 of the whole file.
        sha256: String,
    },
    /// Verifies the hash and keeps the finished file in the move's staging folder. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    FinishMoveUpload {
        /// Upload from `BeginMoveUpload`.
        upload: UploadId,
    },
    /// Imports a staged move on the target: clones each repo, fetches its bundle, imports the
    /// archive in the mode's import mode with agents asleep, and queues the code index. Repeating
    /// it for the same move returns the first result. UI-only.
    /// Returns [`CommandOutput::MoveImportReport`](crate::CommandOutput::MoveImportReport).
    ImportMovedProject {
        /// Move to import.
        id: MoveId,
        /// Move, copy or move back.
        mode: MoveMode,
        /// One line per repo of the project.
        repos: Vec<MoveRepoTarget>,
    },
    /// Throws a move away on the target: its staging folder, a half-imported project and the
    /// folders the import cloned (never folders that existed before). Repeating it is harmless.
    /// UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DiscardMovedProject {
        /// Move to throw away.
        id: MoveId,
    },
    /// Lists the starter and imported templates.
    /// Returns [`CommandOutput::Templates`](crate::CommandOutput::Templates).
    ListTemplates,
    /// Reads one template with its roles, rules, MCP servers and skills.
    /// Returns [`CommandOutput::Template`](crate::CommandOutput::Template). UI-only.
    GetTemplate {
        /// Template id from the gallery.
        template: String,
    },
    /// Imports a template from a file or a git repository on the daemon machine and keeps it
    /// in the gallery. UI-only (file paths and git).
    /// Returns [`CommandOutput::TemplateImported`](crate::CommandOutput::TemplateImported).
    ImportTemplate {
        /// File or git source.
        source: TemplateSourceDto,
    },
    /// Writes a project's roles, rules, MCP servers, skills and autonomy as a `.kastemplate`
    /// file on the daemon machine. Secret values never leave. UI-only (file path).
    /// Returns [`CommandOutput::TemplateExported`](crate::CommandOutput::TemplateExported).
    ExportProjectTemplate {
        /// Project to export.
        project: ProjectId,
        /// Name of the template.
        name: String,
        /// Short description.
        description: String,
        /// Absolute output path; must not exist yet.
        path: String,
    },
    /// What applying a template to a project would add, keep and skip. Writes nothing.
    /// Returns [`CommandOutput::TemplatePreview`](crate::CommandOutput::TemplatePreview).
    PreviewTemplate {
        /// Template id.
        template: String,
        /// Target project.
        project: ProjectId,
    },
    /// Applies a template to a project as one changeset (undo it in Change history).
    /// Returns [`CommandOutput::TemplateApplied`](crate::CommandOutput::TemplateApplied).
    ApplyTemplate {
        /// Template id.
        template: String,
        /// Target project.
        project: ProjectId,
    },
    /// Removes an imported template. Starter templates cannot be removed. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RemoveTemplate {
        /// Template id.
        template: String,
    },
    /// Lists active provider limits. UI-only (device-wide).
    /// Returns [`CommandOutput::Limits`](crate::CommandOutput::Limits).
    ListLimits,
    /// Lists stored account-usage snapshots. UI-only (device-wide).
    /// Returns [`CommandOutput::AccountUsage`](crate::CommandOutput::AccountUsage).
    ListAccountUsage,
    /// Asks the daemon to re-read account usage from every signed-in provider in the
    /// background (at most once per provider every 30 s). Returns at once; fresher readings
    /// arrive as `account_usage_changed`. UI-only (device-wide).
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RefreshAccountUsage,
    /// Stores a pasted attachment from base64 bytes.
    /// Returns [`CommandOutput::Attachment`](crate::CommandOutput::Attachment).
    AddAttachment {
        /// Project that owns the attachment.
        project: ProjectId,
        /// File name (no path separators).
        name: String,
        /// Optional media type; guessed from the name when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        mime: Option<String>,
        /// Attachment bytes. Redacted in `Debug`.
        data_base64: SensitiveString,
    },
    /// Copies a local file into the project attachment store.
    /// Returns [`CommandOutput::Attachment`](crate::CommandOutput::Attachment).
    AddAttachmentFromPath {
        /// Project that owns the attachment.
        project: ProjectId,
        /// Absolute path of a local file (the daemon is local in v1).
        path: String,
    },
    /// Loads attachment metadata for message chips. Unknown ids are skipped.
    /// Returns [`CommandOutput::Attachments`](crate::CommandOutput::Attachments).
    GetAttachments {
        /// Attachment ids to load, in request order.
        ids: Vec<AttachmentId>,
    },
    /// Loads image bytes for thumbnails and the lightbox.
    /// Returns [`CommandOutput::AttachmentContent`](crate::CommandOutput::AttachmentContent).
    GetAttachmentContent {
        /// Attachment whose image bytes to load.
        id: AttachmentId,
    },
    /// Starts, resumes or deduplicates a chunked upload of a file of any size (up to 2 GB).
    /// Returns [`CommandOutput::Upload`](crate::CommandOutput::Upload).
    BeginUpload {
        /// Project that will own the attachment.
        project: ProjectId,
        /// File name (no path separators).
        name: String,
        /// Optional media type; guessed from the name when omitted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        mime: Option<String>,
        /// Total size in bytes.
        size: u64,
        /// Lowercase hex SHA-256 of the whole file.
        sha256: String,
    },
    /// Appends one chunk at `offset`. A wrong offset is a `conflict` that names the expected one.
    /// Returns [`CommandOutput::Upload`](crate::CommandOutput::Upload).
    UploadChunk {
        /// Upload from `BeginUpload`.
        upload: UploadId,
        /// Offset of the first byte of this chunk.
        offset: u64,
        /// Chunk bytes, base64. Redacted in `Debug`.
        data: SensitiveString,
    },
    /// Verifies the hash and stores the finished upload.
    /// Returns [`CommandOutput::Attachment`](crate::CommandOutput::Attachment).
    FinishUpload {
        /// Upload to finish.
        upload: UploadId,
    },
    /// Throws an unfinished upload away. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    CancelUpload {
        /// Upload to cancel.
        upload: UploadId,
    },
    /// Prepares a download of an attachment or a project file or folder.
    /// Returns [`CommandOutput::Download`](crate::CommandOutput::Download).
    BeginDownload {
        /// What to fetch.
        source: DownloadSource,
    },
    /// Reads one chunk of a download.
    /// Returns [`CommandOutput::DownloadChunk`](crate::CommandOutput::DownloadChunk).
    DownloadChunk {
        /// Download from `BeginDownload`.
        download: DownloadId,
        /// Offset of the first byte wanted.
        offset: u64,
    },
    /// Ends a download and removes its temporary zip.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    FinishDownload {
        /// Download to finish.
        download: DownloadId,
    },
    /// Resumes a `waiting_limit` agent immediately (probe). Returns
    /// [`CommandOutput::Agent`](crate::CommandOutput::Agent).
    ResumeAgentNow {
        /// Agent to resume now.
        agent: AgentId,
    },
    /// Size and health of a project's memory.
    /// Returns [`CommandOutput::MemoryStatus`](crate::CommandOutput::MemoryStatus).
    MemoryStatus {
        /// Project whose memory to inspect.
        project_id: ProjectId,
    },
    /// Searches project memory, or browses live records when `query` is empty.
    /// Returns [`CommandOutput::MemorySearch`](crate::CommandOutput::MemorySearch).
    SearchMemory {
        /// Project to search.
        project_id: ProjectId,
        /// Free-text query. Empty means browse live records.
        query: String,
        /// Kind filter; empty means every kind.
        kinds: Vec<SearchKind>,
        /// Hit limit; omitted uses 50, capped at 100.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// Loads one authored memory record and its supersede history.
    /// Returns [`CommandOutput::MemoryRecord`](crate::CommandOutput::MemoryRecord).
    GetMemoryRecord {
        /// Project that owns the record.
        project_id: ProjectId,
        /// Record to load.
        record_id: MemoryRecordId,
    },
    /// Saves a new authored record as the user.
    /// Returns [`CommandOutput::MemoryRecord`](crate::CommandOutput::MemoryRecord).
    RememberMemoryRecord {
        /// Project that will own the record.
        project_id: ProjectId,
        /// Record kind.
        kind: MemoryKind,
        /// Title.
        title: String,
        /// Body.
        body: String,
        /// Tags.
        tags: Vec<String>,
    },
    /// Replaces a live record with a successor body, authored as the user.
    /// Returns [`CommandOutput::MemoryRecord`](crate::CommandOutput::MemoryRecord).
    SupersedeMemoryRecord {
        /// Project that owns the record.
        project_id: ProjectId,
        /// Live record to replace.
        record_id: MemoryRecordId,
        /// New body for the successor.
        body: String,
    },
    /// Withdraws an active or proposed record.
    /// Returns [`CommandOutput::MemoryRecord`](crate::CommandOutput::MemoryRecord).
    RetireMemoryRecord {
        /// Project that owns the record.
        project_id: ProjectId,
        /// Record to retire.
        record_id: MemoryRecordId,
    },
    /// Turns semantic search on or off. Persists the flag; does not download the model.
    /// Returns [`CommandOutput::SemanticSearch`](crate::CommandOutput::SemanticSearch).
    SetSemanticSearch {
        /// Whether semantic search should be on.
        enabled: bool,
    },
    /// Reads the device-wide semantic-search switch. UI-only.
    /// Returns [`CommandOutput::SemanticSearch`](crate::CommandOutput::SemanticSearch).
    GetSemanticSearch,
    /// Reads the device resource view. UI-only.
    /// Returns [`CommandOutput::Resources`](crate::CommandOutput::Resources).
    GetResources,
    /// Sets or clears the device profile override. UI-only. `null` detects from hardware.
    /// Returns [`CommandOutput::Resources`](crate::CommandOutput::Resources).
    SetDeviceProfile {
        /// Profile override, or `null` to detect.
        #[serde(default)]
        profile: Option<crate::DeviceProfile>,
    },
    /// Reads whether git is installed and the global commit identity. UI-only.
    /// Returns [`CommandOutput::GitSetup`](crate::CommandOutput::GitSetup).
    GetGitSetup,
    /// Starts the git install for this OS (macOS opens Apple's installer; Linux returns the
    /// command to run). UI-only.
    /// Returns [`CommandOutput::GitSetup`](crate::CommandOutput::GitSetup).
    InstallGit,
    /// Saves the global git `user.name` and `user.email`. UI-only.
    /// Returns [`CommandOutput::GitSetup`](crate::CommandOutput::GitSetup).
    SetGitIdentity {
        /// Commit author name; must not be empty.
        name: String,
        /// Commit author email; must contain `@`.
        email: String,
    },
    /// Turns faster background indexing (idle and plugged in) on or off. UI-only.
    /// Returns [`CommandOutput::Resources`](crate::CommandOutput::Resources).
    SetFastIndexing {
        /// Whether indexing may speed up while the machine is idle and plugged in.
        enabled: bool,
    },
    /// Turns the light lane on or off: a command known to be small may start beside a
    /// running heavy one. UI-only.
    /// Returns [`CommandOutput::Resources`](crate::CommandOutput::Resources).
    SetLightLane {
        /// Whether the light lane is open.
        enabled: bool,
    },
    /// Switches command limits back to automatic. UI-only.
    /// Returns [`CommandOutput::Resources`](crate::CommandOutput::Resources).
    UseAutomaticLimits,
    /// Reads the device's agent session policy. UI-only.
    /// Returns [`CommandOutput::SessionPolicy`](crate::CommandOutput::SessionPolicy).
    GetSessionPolicy,
    /// Validates, stores and applies the device's agent session policy. UI-only.
    /// Returns [`CommandOutput::SessionPolicy`](crate::CommandOutput::SessionPolicy).
    SetSessionPolicy {
        /// New policy.
        policy: crate::SessionPolicy,
    },
    /// Reads live agent sessions, the cap and the start queue. UI-only.
    /// Returns [`CommandOutput::SessionSlots`](crate::CommandOutput::SessionSlots).
    GetSessionSlots,
    /// Cached storage report for a project.
    /// Returns [`CommandOutput::Storage`](crate::CommandOutput::Storage).
    GetStorage {
        /// Project whose zone to describe.
        project_id: ProjectId,
    },
    /// Sets the device budget for build output in agent worktrees. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetBuildBudget {
        /// Budget in bytes; omitted returns to the default for the disk.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        bytes: Option<u64>,
    },
    /// Removes storage items according to actor rules. The UI is the user actor.
    /// Returns [`CommandOutput::Cleanup`](crate::CommandOutput::Cleanup).
    CleanupStorage {
        /// Project whose items to clean.
        project_id: ProjectId,
        /// One item, every free item, or every free and auto item.
        request: crate::CleanupRequest,
        /// Required to remove a dirty or unmerged Keep worktree.
        confirmed: bool,
    },
    /// Walks the project zone now and returns a fresh report. UI-only.
    /// Returns [`CommandOutput::Storage`](crate::CommandOutput::Storage).
    RescanStorage {
        /// Project whose zone to rescan.
        project_id: ProjectId,
    },
    /// Dismisses an agent's request to remove a Keep item. UI-only.
    /// Returns [`CommandOutput::Storage`](crate::CommandOutput::Storage).
    DismissStorageRequest {
        /// Project that owns the item.
        project_id: ProjectId,
        /// Storage item id.
        item_id: String,
    },
    /// Depth-limited plan tree. Returns [`CommandOutput::PlanOverview`](crate::CommandOutput::PlanOverview).
    GetPlanOverview {
        /// Project whose plan to read.
        project_id: ProjectId,
        /// Maximum node depth; omitted returns the whole tree.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        depth: Option<u32>,
    },
    /// One plan node with breadcrumb, children and tasks. Returns [`CommandOutput::PlanNodeDetail`](crate::CommandOutput::PlanNodeDetail).
    GetPlanNode {
        /// Project that owns the node.
        project_id: ProjectId,
        /// Node to load.
        node_id: PlanNodeId,
    },
    /// One phase with its tasks. Returns [`CommandOutput::PlanPhaseDetail`](crate::CommandOutput::PlanPhaseDetail).
    GetPlanPhase {
        /// Project that owns the phase.
        project_id: ProjectId,
        /// Phase to load.
        phase_id: PhaseId,
    },
    /// Product and per-phase progress. Returns [`CommandOutput::PlanProgress`](crate::CommandOutput::PlanProgress).
    GetPlanProgress {
        /// Project whose progress to read.
        project_id: ProjectId,
    },
    /// Canvas boxes for visible plan nodes. Returns [`CommandOutput::PlanLayout`](crate::CommandOutput::PlanLayout).
    GetPlanLayout {
        /// Project whose layout to compute.
        project_id: ProjectId,
        /// Nodes whose subtrees are hidden.
        collapsed: Vec<PlanNodeId>,
    },
    /// Creates or updates a plan node. Returns [`CommandOutput::PlanNode`](crate::CommandOutput::PlanNode).
    UpsertPlanNode {
        /// Project that owns the node.
        project_id: ProjectId,
        /// Existing node to update; omitted creates a node.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        node_id: Option<PlanNodeId>,
        /// Node fields.
        input: PlanNodeInput,
    },
    /// Deletes a plan node. Returns [`CommandOutput::PlanDeleted`](crate::CommandOutput::PlanDeleted).
    DeletePlanNode {
        /// Project that owns the node.
        project_id: ProjectId,
        /// Node to delete.
        node_id: PlanNodeId,
        /// When true, delete the subtree; otherwise children are refused.
        cascade: bool,
    },
    /// Stores a plan edge. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    LinkPlanNodes {
        /// Project that owns the nodes.
        project_id: ProjectId,
        /// Edge to store.
        edge: PlanEdge,
    },
    /// Removes a plan edge. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    UnlinkPlanNodes {
        /// Project that owns the nodes.
        project_id: ProjectId,
        /// Edge to remove.
        edge: PlanEdge,
    },
    /// Creates or updates a phase. Returns [`CommandOutput::PlanPhase`](crate::CommandOutput::PlanPhase).
    UpsertPlanPhase {
        /// Project that owns the phase.
        project_id: ProjectId,
        /// Existing phase to update; omitted creates a phase.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        phase_id: Option<PhaseId>,
        /// Phase fields.
        input: PlanPhaseInput,
    },
    /// Deletes a phase. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DeletePlanPhase {
        /// Project that owns the phase.
        project_id: ProjectId,
        /// Phase to delete.
        phase_id: PhaseId,
        /// Phase that receives the deleted phase's tasks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reassign_to: Option<PhaseId>,
    },
    /// Replaces a task's phase, nodes and estimate. Returns [`CommandOutput::Task`](crate::CommandOutput::Task).
    SetTaskPlan {
        /// Project that owns the task.
        project_id: ProjectId,
        /// Task to update.
        task_id: TaskId,
        /// Phase to assign; omitted clears the phase.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        phase_id: Option<PhaseId>,
        /// Plan nodes to link. Empty clears the links.
        node_ids: Vec<PlanNodeId>,
        /// Estimate to store; omitted clears the estimate.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        estimate: Option<Estimate>,
    },
    /// Lists project rules. Empty `statuses` means Active only.
    /// Returns [`CommandOutput::Rules`](crate::CommandOutput::Rules).
    ListRules {
        /// Project whose rules to list.
        project_id: ProjectId,
        /// Statuses to keep; empty selects Active.
        #[serde(default)]
        statuses: Vec<RecordStatus>,
        /// Exact tag match, if set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        tag: Option<String>,
        /// Exact scope match, if set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        scope: Option<RuleScope>,
    },
    /// Loads one rule and its supersede history.
    /// Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    GetRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Rule to load.
        rule_id: MemoryRecordId,
    },
    /// Adds an Active rule as the user.
    /// Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    AddRule {
        /// Project that will own the rule.
        project_id: ProjectId,
        /// Rule fields.
        input: RuleInput,
    },
    /// Activates a proposed rule. Optional `edit` replaces the text first.
    /// Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    ApproveRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Proposed rule to activate.
        rule_id: MemoryRecordId,
        /// Edited fields stored before activation.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        edit: Option<RuleInput>,
    },
    /// Rejects a proposed rule. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RejectRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Proposed rule to reject.
        rule_id: MemoryRecordId,
        /// Optional reject reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// Puts a retired rule (rejected, or approved and later retired) back to Proposed.
    /// Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    RestoreRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Retired rule to restore.
        rule_id: MemoryRecordId,
    },
    /// Puts back every rule a coordinator review batch decided and nobody changed since.
    /// Returns [`CommandOutput::RuleBatchUndone`](crate::CommandOutput::RuleBatchUndone).
    UndoRuleBatch {
        /// Project that owns the rules.
        project_id: ProjectId,
        /// Batch id from `GetLastRuleBatch` or the review answer.
        batch_id: String,
    },
    /// Newest coordinator review batch. Returns
    /// [`CommandOutput::LastRuleBatch`](crate::CommandOutput::LastRuleBatch).
    GetLastRuleBatch {
        /// Project whose batch to read.
        project_id: ProjectId,
    },
    /// Supersedes an Active rule. Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    EditRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Active rule to replace.
        rule_id: MemoryRecordId,
        /// Successor fields.
        input: RuleInput,
    },
    /// Retires an Active or Proposed rule. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RetireRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Rule to retire.
        rule_id: MemoryRecordId,
        /// Optional retire reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// Records that the user confirmed a rule. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    ConfirmRule {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Rule to confirm.
        rule_id: MemoryRecordId,
    },
    /// Lists stale Active rules. Returns [`CommandOutput::StaleRules`](crate::CommandOutput::StaleRules).
    ListStaleRules {
        /// Project whose stale rules to list.
        project_id: ProjectId,
    },
    /// Lists duplicate and conflict pairs among Active rules.
    /// Returns [`CommandOutput::RuleConflicts`](crate::CommandOutput::RuleConflicts).
    ListRuleConflicts {
        /// Project whose conflicts to list.
        project_id: ProjectId,
    },
    /// Checks a draft rule against Active and Proposed rules.
    /// Returns [`CommandOutput::RuleIssues`](crate::CommandOutput::RuleIssues).
    CheckRule {
        /// Project whose rules to check against.
        project_id: ProjectId,
        /// Draft rule.
        input: RuleInput,
        /// Rule to skip (the one being edited).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        exclude: Option<MemoryRecordId>,
    },
    /// Lists tracked rule files the user can import.
    /// Returns [`CommandOutput::RuleImportSources`](crate::CommandOutput::RuleImportSources).
    ListRuleImportSources {
        /// Project whose primary repo to scan.
        project_id: ProjectId,
    },
    /// Splits one import source into candidates with hygiene hits.
    /// Returns [`CommandOutput::RuleImportPreview`](crate::CommandOutput::RuleImportPreview).
    PreviewRuleImport {
        /// Project that owns the file.
        project_id: ProjectId,
        /// Repo-relative path from [`Self::ListRuleImportSources`].
        path: String,
    },
    /// Stores chosen candidates as Active imported rules.
    /// Returns [`CommandOutput::Rules`](crate::CommandOutput::Rules).
    ImportRules {
        /// Project that will own the rules.
        project_id: ProjectId,
        /// Rules to store. Between 1 and 200 items.
        rules: Vec<RuleInput>,
    },
    /// Renders Active rules in the given file format.
    /// Returns [`CommandOutput::RuleExport`](crate::CommandOutput::RuleExport).
    ExportRules {
        /// Project whose active rules to render.
        project_id: ProjectId,
        /// Target file format.
        format: RuleFileFormat,
    },
    /// Replaces the checks that enforce a rule.
    /// Returns [`CommandOutput::Rule`](crate::CommandOutput::Rule).
    SetRuleChecks {
        /// Project that owns the rule.
        project_id: ProjectId,
        /// Active or Proposed rule whose checks to replace.
        rule_id: MemoryRecordId,
        /// Checks to store.
        checks: Vec<RuleCheck>,
    },
    /// Loads the context pack for a task.
    /// Returns [`CommandOutput::TaskContext`](crate::CommandOutput::TaskContext).
    GetTaskContext {
        /// Project that owns the task.
        project_id: ProjectId,
        /// Task whose context to load.
        task_id: TaskId,
        /// When `true`, rebuild the pack now; when `false`, return the latest snapshot.
        live: bool,
    },
    /// Newest project-feed entries. Default limit 50, max 500.
    /// Returns [`CommandOutput::Feed`](crate::CommandOutput::Feed).
    ListFeed {
        /// Project whose feed to list.
        project: ProjectId,
        /// Return entries strictly older than this id.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        before: Option<FeedEntryId>,
        /// Page size; omitted uses 50, capped at 500.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// Reports for a project (newest first) or one task (oldest first).
    /// Returns [`CommandOutput::Reports`](crate::CommandOutput::Reports).
    ListReports {
        /// Project whose reports to list.
        project: ProjectId,
        /// Restrict to one task; omitted lists the project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        task: Option<TaskId>,
        /// Page size; omitted uses 50, capped at 500.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// Policy, run state and budget use for a project.
    /// Returns [`CommandOutput::Autonomy`](crate::CommandOutput::Autonomy).
    GetAutonomy {
        /// Project whose autonomy to read.
        project: ProjectId,
    },
    /// Replaces the project's autonomy policy.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetAutonomyPolicy {
        /// Project whose policy to replace.
        project: ProjectId,
        /// New policy.
        policy: AutonomyPolicy,
    },
    /// Pauses autonomy until the user resumes.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    PauseAutonomy {
        /// Project to pause.
        project: ProjectId,
    },
    /// Starts a new autonomy run, resetting counters and the budget clock.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    ResumeAutonomy {
        /// Project to resume.
        project: ProjectId,
    },
    /// Secret metadata for a project. Values are never included.
    /// Returns [`CommandOutput::Secrets`](crate::CommandOutput::Secrets).
    ListSecrets {
        /// Project whose secrets to list.
        project: ProjectId,
        /// Restrict to this repo plus project-scoped secrets.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        repo: Option<RepoId>,
        /// Restrict to this environment label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        env: Option<String>,
    },
    /// Creates a secret. The value travels UI → daemon only.
    /// Returns [`CommandOutput::Secret`](crate::CommandOutput::Secret).
    CreateSecret {
        /// Owning project.
        project: ProjectId,
        /// Env-var style name.
        name: String,
        /// Short description shown to agents.
        description: String,
        /// Project or repo scope.
        scope: SecretScopeDto,
        /// Environment label.
        env: String,
        /// Vault value. Redacted in `Debug`.
        value: SensitiveString,
        /// Who may use the secret. Omitted means every role.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        roles: Option<RoleFilterDto>,
    },
    /// Updates description and/or vault value.
    /// Returns [`CommandOutput::Secret`](crate::CommandOutput::Secret).
    UpdateSecret {
        /// Secret to update.
        secret: SecretId,
        /// Replacement description.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        description: Option<String>,
        /// Replacement vault value. Redacted in `Debug`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        value: Option<SensitiveString>,
    },
    /// Deletes metadata and the vault value.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DeleteSecret {
        /// Secret to delete.
        secret: SecretId,
    },
    /// Newest injection rows of a project. Values are never included.
    /// Returns [`CommandOutput::SecretUses`](crate::CommandOutput::SecretUses).
    ListSecretUses {
        /// Project whose audit rows to list.
        project: ProjectId,
        /// Maximum number of rows to return.
        limit: u32,
        /// Restrict to this secret.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        secret: Option<SecretId>,
        /// Restrict to this agent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        agent: Option<AgentId>,
    },
    /// Returns a secret value after OS user-presence. UI-only. Never on MCP.
    /// Returns [`CommandOutput::SecretValue`](crate::CommandOutput::SecretValue).
    RevealSecret {
        /// Secret whose value to reveal.
        secret: SecretId,
    },
    /// Replaces the vault value and lists running commands that resolved it. UI-only.
    /// Returns [`CommandOutput::SecretRotated`](crate::CommandOutput::SecretRotated).
    RotateSecret {
        /// Secret to rotate.
        secret: SecretId,
        /// Replacement vault value. Redacted in `Debug`.
        value: SensitiveString,
    },
    /// One-shot in-memory grant for `(agent, secret)` until the next successful resolve. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    AllowSecretOnce {
        /// Owning project.
        project: ProjectId,
        /// Agent that may use the secret once.
        agent: AgentId,
        /// Secret to grant once.
        secret: SecretId,
    },
    /// Records a denied grant on the audit log. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DenySecretGrant {
        /// Owning project.
        project: ProjectId,
        /// Secret that was denied.
        secret: SecretId,
        /// Agent that was refused, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        agent: Option<AgentId>,
    },
    /// Kills and re-runs commands that resolved a rotated secret. UI-only.
    /// Returns [`CommandOutput::RestartedCommands`](crate::CommandOutput::RestartedCommands).
    RestartCommands {
        /// Owning project.
        project: ProjectId,
        /// Runs to restart.
        runs: Vec<CommandId>,
        /// Secret whose new value is re-injected.
        secret: SecretId,
    },
    /// Replaces who may use a secret.
    /// Returns [`CommandOutput::Secret`](crate::CommandOutput::Secret).
    SetSecretRoles {
        /// Secret to update.
        secret: SecretId,
        /// New role filter.
        roles: RoleFilterDto,
    },
    /// Newest questions of a project.
    /// Returns [`CommandOutput::Questions`](crate::CommandOutput::Questions).
    ListQuestions {
        /// Project whose questions to list.
        project: ProjectId,
        /// When true, only open and escalated questions.
        open_only: bool,
        /// Maximum number of questions to return.
        limit: u32,
    },
    /// Loads one question by id.
    /// Returns [`CommandOutput::Question`](crate::CommandOutput::Question).
    GetQuestion {
        /// Question to load.
        id: QuestionId,
    },
    /// Answers a question as the user.
    /// Returns [`CommandOutput::Question`](crate::CommandOutput::Question).
    AnswerQuestion {
        /// Question to answer.
        id: QuestionId,
        /// The user's own words; may be empty when options are chosen.
        answer: String,
        /// Indices of the chosen options.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        chosen: Option<Vec<u32>>,
        /// Optional save-as choice.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        save_as: Option<SaveAsDto>,
    },
    /// Escalates an open question to the user.
    /// Returns [`CommandOutput::Question`](crate::CommandOutput::Question).
    EscalateQuestion {
        /// Question to escalate.
        id: QuestionId,
        /// Optional note for the user.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        note: Option<String>,
    },
    /// The user dismisses an open or escalated question.
    /// Returns [`CommandOutput::Question`](crate::CommandOutput::Question).
    CancelQuestion {
        /// Question to cancel.
        id: QuestionId,
    },
    /// Newest changesets of a project.
    /// Returns [`CommandOutput::Changesets`](crate::CommandOutput::Changesets).
    ListChangesets {
        /// Project whose changesets to list.
        project: ProjectId,
        /// When true, only changesets that still have a Pending item.
        open_only: bool,
        /// Maximum number of changesets to return.
        limit: u32,
    },
    /// Loads one changeset of `project`.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    GetChangeset {
        /// Owning project.
        project: ProjectId,
        /// Changeset to load.
        id: ChangesetId,
    },
    /// Proposes settings changes as the user; every item applies.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    ProposeChanges {
        /// Owning project.
        project: ProjectId,
        /// Why the changes are proposed.
        reason: String,
        /// Items in the tagged `ChangeKind` shape.
        items: Vec<ChangeKindDto>,
    },
    /// Approves one Pending item, or every Pending item when `index` is omitted.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    ApproveChange {
        /// Owning project.
        project: ProjectId,
        /// Changeset to approve.
        id: ChangesetId,
        /// Item index, or omitted for every Pending item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u16>,
    },
    /// Rejects one Pending item, or every Pending item when `index` is omitted.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    RejectChange {
        /// Owning project.
        project: ProjectId,
        /// Changeset to reject.
        id: ChangesetId,
        /// Item index, or omitted for every Pending item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u16>,
    },
    /// Retries a Failed item.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    RetryChange {
        /// Owning project.
        project: ProjectId,
        /// Changeset that holds the item.
        id: ChangesetId,
        /// Failed item index.
        index: u16,
    },
    /// Undoes one Applied item, or every undoable Applied item when `index` is omitted.
    /// Returns [`CommandOutput::Changeset`](crate::CommandOutput::Changeset).
    UndoChange {
        /// Owning project.
        project: ProjectId,
        /// Changeset to undo.
        id: ChangesetId,
        /// Item index, or omitted for every undoable Applied item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u16>,
    },
    /// Scans the project's repos and builds the onboarding changeset.
    /// Returns [`CommandOutput::Onboarding`](crate::CommandOutput::Onboarding).
    OnboardProject {
        /// Project to onboard.
        project: ProjectId,
    },
    /// Loads stored onboarding findings for a changeset of `project`.
    /// Returns [`CommandOutput::OnboardingFindings`](crate::CommandOutput::OnboardingFindings).
    GetOnboardingFindings {
        /// Owning project.
        project: ProjectId,
        /// Onboarding changeset id.
        id: ChangesetId,
    },
    /// Reads when onboarding last ran for `project`.
    /// Returns [`CommandOutput::OnboardingStatus`](crate::CommandOutput::OnboardingStatus).
    GetOnboardingStatus {
        /// Project to read.
        project: ProjectId,
    },
    /// Reads the project settings snapshot for the settings screens.
    /// Returns [`CommandOutput::ProjectSettings`](crate::CommandOutput::ProjectSettings).
    GetProjectSettings {
        /// Project whose settings to read.
        project: ProjectId,
        /// Section to fill; omitted means every section.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        section: Option<SettingsSectionDto>,
    },
    /// MCP servers of a project, including repo-file servers. Values are never included.
    /// Returns [`CommandOutput::McpServers`](crate::CommandOutput::McpServers).
    ListMcpServers {
        /// Project whose servers to list.
        project: ProjectId,
    },
    /// Adds an MCP server immediately. Secret-looking plain values move into the vault.
    /// Returns [`CommandOutput::McpServer`](crate::CommandOutput::McpServer).
    AddMcpServer {
        /// Owning project.
        project: ProjectId,
        /// Name, transport and roles. Bindings may carry plain values.
        input: McpServerWriteDto,
    },
    /// Replaces roles of a stored MCP server. Transport in `input` is kept when bindings have no values.
    /// Returns [`CommandOutput::McpServer`](crate::CommandOutput::McpServer).
    UpdateMcpServer {
        /// Owning project.
        project: ProjectId,
        /// Server name (unique per project).
        id: String,
        /// Replacement roles, and transport when bindings carry values.
        input: McpServerWriteDto,
    },
    /// Removes a stored MCP server.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RemoveMcpServer {
        /// Owning project.
        project: ProjectId,
        /// Server name.
        id: String,
    },
    /// Enables or disables a stored MCP server.
    /// Returns [`CommandOutput::McpServer`](crate::CommandOutput::McpServer).
    SetMcpServerEnabled {
        /// Owning project.
        project: ProjectId,
        /// Server name.
        id: String,
        /// Target enabled flag.
        enabled: bool,
    },
    /// Built-in MCP catalog. Required env names only.
    /// Returns [`CommandOutput::McpCatalog`](crate::CommandOutput::McpCatalog).
    ListMcpCatalog,
    /// Parses pasted MCP JSON without writing. Names of keys that would move to the vault.
    /// Returns [`CommandOutput::McpJsonParsed`](crate::CommandOutput::McpJsonParsed).
    ParseMcpJson {
        /// Project that would receive the servers.
        project: ProjectId,
        /// Pasted JSON text.
        text: String,
    },
    /// Parses pasted JSON, moves secret-looking values into the vault, and adds each server.
    /// Returns [`CommandOutput::McpJsonAdded`](crate::CommandOutput::McpJsonAdded).
    AddMcpServersFromJson {
        /// Owning project.
        project: ProjectId,
        /// Pasted JSON text.
        text: String,
        /// Roles applied to every added server.
        roles: RoleFilterDto,
    },
    /// Skills of a project, including the global library.
    /// Returns [`CommandOutput::Skills`](crate::CommandOutput::Skills).
    ListSkills {
        /// Project whose skills to list.
        project: ProjectId,
    },
    /// Imports a skill immediately. `global` writes the user library.
    /// Returns [`CommandOutput::Skill`](crate::CommandOutput::Skill).
    AddSkill {
        /// Owning project.
        project: ProjectId,
        /// Name, source and roles.
        input: SkillInputDto,
        /// True to store the skill in the global library.
        global: bool,
    },
    /// Re-imports a stored skill from its source.
    /// Returns [`CommandOutput::Skill`](crate::CommandOutput::Skill).
    RefreshSkill {
        /// Owning project.
        project: ProjectId,
        /// Skill name.
        name: String,
    },
    /// Removes a stored skill. Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RemoveSkill {
        /// Owning project.
        project: ProjectId,
        /// Skill name.
        name: String,
    },
    /// Replaces the role filter of a project skill.
    /// Returns [`CommandOutput::Skill`](crate::CommandOutput::Skill).
    SetSkillRoles {
        /// Owning project.
        project: ProjectId,
        /// Skill name.
        name: String,
        /// Requested roles.
        roles: RoleFilterDto,
    },
    /// Token usage summary. `project: None` is every project. UI-only.
    /// Returns [`CommandOutput::UsageSummary`](crate::CommandOutput::UsageSummary).
    GetUsageSummary {
        /// Restrict to one project; omitted is every project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
        /// Time window.
        window: UsageWindowDto,
        /// Grouping of the rows.
        group: UsageGroupDto,
    },
    /// Standing budget statuses. `project: None` is every budget. UI-only.
    /// Returns [`CommandOutput::Budgets`](crate::CommandOutput::Budgets).
    ListBudgets {
        /// Restrict to one project; omitted lists every budget.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
    },
    /// Creates or replaces a standing budget. UI-only.
    /// Returns [`CommandOutput::Budget`](crate::CommandOutput::Budget).
    SaveBudget {
        /// Budget fields.
        input: BudgetInputDto,
    },
    /// Deletes a standing budget. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    DeleteBudget {
        /// Budget to delete.
        id: BudgetId,
    },
    /// Model stats for finished tasks. `project: None` is every project. UI-only.
    /// Returns [`CommandOutput::ModelStats`](crate::CommandOutput::ModelStats).
    GetModelStats {
        /// Restrict to one project; omitted is every project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        project: Option<ProjectId>,
        /// Time window for `finished_at`.
        window: StatsWindowDto,
    },
    /// Reviewer policy for a project. UI-only.
    /// Returns [`CommandOutput::ReviewerPolicy`](crate::CommandOutput::ReviewerPolicy).
    GetReviewerPolicy {
        /// Project id.
        project: ProjectId,
    },
    /// Replaces the reviewer policy. UI-only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetReviewerPolicy {
        /// Project id.
        project: ProjectId,
        /// Whether the reviewer runs on completed tasks.
        enabled: bool,
        /// Chosen reviewer model; omitted means suggestion.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        choice: Option<ModelChoice>,
    },
    /// Stored reviewer records for one task. UI-only.
    /// Returns [`CommandOutput::TaskReviews`](crate::CommandOutput::TaskReviews).
    ListTaskReviews {
        /// Project id.
        project: ProjectId,
        /// Task id.
        task: TaskId,
    },
    /// Lists paired remote devices. Full or local sessions only.
    /// Returns [`CommandOutput::PairedClients`](crate::CommandOutput::PairedClients).
    ListPairedClients,
    /// Revokes a paired device and drops its live sessions. Full or local sessions only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    RevokeClient {
        /// Device public key, standard base64.
        key: String,
    },
    /// Changes a paired device's permission. Full or local sessions only.
    /// Returns [`CommandOutput::Done`](crate::CommandOutput::Done).
    SetDevicePermission {
        /// Device public key, standard base64.
        key: String,
        /// New permission.
        permission: DevicePermission,
    },
    /// Creates a one-time pairing code. Full or local sessions only.
    /// Returns [`CommandOutput::PairingCode`](crate::CommandOutput::PairingCode).
    CreatePairingCode {
        /// Permission the paired device will get.
        permission: DevicePermission,
        /// Optional label for the new device.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        name: Option<String>,
    },
    /// Lists audited remote commands, newest first. Full or local sessions only.
    /// Returns [`CommandOutput::RemoteAudit`](crate::CommandOutput::RemoteAudit).
    ListRemoteAudit {
        /// Maximum rows to return.
        limit: u32,
        /// Restrict to one device (public key, standard base64).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        client: Option<String>,
    },
    /// Lists sub-folders (directories only) of `path`, or of the daemon user's home when omitted.
    /// Confined to the home folder and project storage zones. Read-only.
    /// Returns [`CommandOutput::DirListing`](crate::CommandOutput::DirListing).
    BrowseDirs {
        /// Folder to list (absolute, on the daemon's machine).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        path: Option<String>,
    },
    /// Clones a repository on the daemon's machine with its own git credentials.
    /// Returns [`CommandOutput::ClonedRepo`](crate::CommandOutput::ClonedRepo).
    CloneRepo {
        /// Repository URL (no credentials inside).
        url: String,
        /// Absolute target folder inside the allowed roots.
        into: String,
    },
    /// Creates one folder on the daemon's machine, inside the same roots as
    /// [`Command::BrowseDirs`]. Nothing is ever overwritten.
    /// Returns [`CommandOutput::DirListing`](crate::CommandOutput::DirListing) of the new folder.
    CreateDir {
        /// Folder to create it in (absolute, existing).
        parent: String,
        /// Name of the new folder: one path segment without a leading dot.
        name: String,
    },
}
