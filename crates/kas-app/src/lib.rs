//! Application layer: use cases and the ports (traits) that adapters implement.
//!
//! Defines application services and the port traits that adapters fulfil. Depends only on
//! `kas-domain`. Keeps storage, process, network and provider details out of public signatures;
//! concrete adapters live in their own crates and wire in through these ports.

mod deps;
mod error;
mod events;
mod path_check;
pub mod ports;
pub mod prompts;
pub mod services;
#[cfg(feature = "testing")]
pub mod testing;
mod unix_secs;

pub use deps::Deps;
pub use error::{AppError, AppResult, provider_not_supported_yet};
pub use events::{AppEvent, BroadcastEventBus, EventBus, EventStream};
pub use ports::{
    AccountLabel, AccountUsageRepo, AgentConnector, AgentRepo, AgentSession, Artifact,
    ArtifactFetcher, AttachmentFiles, AttachmentRepo, AuthMethod, BackupInfo, BackupList,
    BackupReason, BackupStore, BinarySource, BranchReview, CancelFlag, Checkpoint, CheckpointList,
    Clock, CommandRunner, DetectedRepo, DoctorReport, EventLog, EventSink, FileChange, FolderScan,
    FolderScanner, IdGen, InstallPlan, InstallPlanner, InstallProgress, InstallStep, LaunchPrep,
    LaunchSpec, LimitState, LimitTimerRepo, McpAccess, McpEndpoint, McpToolset, MergeOutcome,
    MessageDeliverer, MessageRepo, ModelCatalogRepo, ModelCatalogSource, ModelDiscovery,
    ModelOption, NoopDeliverer, NoopLaunchPrep, OWN_MCP_SERVER, PermissionPrompt, PermissionRepo,
    ProcessEnv, ProgressParser, ProgressParsers, ProjectAssets, ProjectIdentityUndoRepo,
    ProjectRepo, PromptAttachment, PromptInput, ProviderAuth, ProviderAvailability, ProviderHealth,
    ProviderInfo, ProviderSetup, ProviderSetupState, ProviderSetupStatus, RestoreOutcome,
    RunningProcess, SecretStore, SettingsRepo, SetupProblem, SignInProgress, SignInStart,
    StoredFile, StoredModelCatalog, StoredSettings, SystemLoad, SystemMonitor, TaskRepo, Timestamp,
    ToolHealth, Unpack, UrlOpener, Verify, Workspace, WorktreeRemoval, validate_version,
};
pub use prompts::{COORDINATOR as COORDINATOR_PROMPT, INBOX as INBOX_PROMPT};
pub use services::{
    ATTACHMENT_MAX_BYTES, AgentService, ApproveOutcome, AttachmentService, BACKOFF_MINUTES,
    CONTINUE_PROMPT, CheckpointService, CheckpointTarget, CommandDeps, CommandFilter,
    CommandLimits, CommandService, CoordinatorService, DEFAULT_KEEP_DAILY, DataService, Delay,
    DeliveryPolicy, EditOrigin, FOLLOW_UP_GAP, GuardOutcome, GuardState, InstantDelay,
    KEEP_DAILY_MAX, KEEP_DAILY_MIN, LimitService, MailboxNotifier, MailboxService, MemoryPolicy,
    ModelCatalogService, ModelCatalogView, NewProject, PanicPreview, PanicReport, PanicService,
    PauseAll, ProjectService, ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService,
    RESET_GRACE, RecordingDelay, ReviewService, ReviewTarget, RollbackOutcome, RunCommandRequest,
    SettingsService, StopAllCommands, TaskCheckpoints, TaskReview, TaskService, TokioDelay, admit,
    append_prompt_fallback, build_agent_graph, guard_decision, resolve_model, result_prompt,
};
