//! Application ports: traits that adapters implement.

mod account_usage;
mod agent;
mod archive;
mod archive_import;
mod attachment_files;
mod attachments;
mod autonomy;
mod backup_store;
mod changesets;
mod code_indexer;
mod code_map;
mod command_history;
mod command_journal;
mod commands;
mod context_snapshots;
mod delivery;
mod doctor;
mod embedder;
mod env_guard;
mod event_log;
mod folder_scan;
mod forge;
mod forge_types;
mod gate;
mod git_setup;
mod launch_mcp;
mod launch_prep;
mod launch_spec;
mod limit_timers;
mod mcp_access;
mod memory;
mod merge_queue;
mod model_catalog;
mod onboarding;
mod output_bytes;
mod plan;
mod preview;
mod processes;
mod project_assets;
mod prompt_input;
mod prompt_queue;
mod provider_auth;
mod provider_install;
mod provider_setup;
mod questions;
mod remote;
mod repo_files;
mod reports;
mod repos;
mod resources;
mod reviews;
mod rules;
mod run_log;
mod search_index;
mod secrets;
mod sessions;
mod settings_repo;
mod skill_files;
mod storage;
mod summaries;
mod summarizer;
mod system;
mod templates;
mod tooling;
mod transfer;
mod update;
mod usage;
mod user_presence;
mod workspace;
mod workspace_types;

pub use account_usage::{AccountUsageProbe, AccountUsageRepo, ConnectedProviders};
pub use agent::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, McpEndpoint, ModelOption, OWN_MCP_SERVER,
    PermissionPrompt, ProcessEnv, PromptAttachment, ProviderAvailability, ProviderHealth,
    ProviderInfo,
};
pub use archive::{
    ARCHIVE_FORMAT, ARCHIVE_FORMAT_VERSION, ArchiveManifest, ArchiveOptions, ArchiveOrigin,
    ArchivePlan, ArchiveProject, ArchiveSink, ArchiveSource, ArchiveUnpacker, EntityEntry,
    ExportProgress, MANIFEST_FILE, ManifestProject, ProgressFn, ProjectScan, UnpackedArchive,
};
pub use archive_import::{
    ArchiveImport, ImportedRepo, ProjectImportPlan, ProjectImported, RepoCloner, RepoPlacement,
    WriteMode,
};
pub use attachment_files::{AttachmentFiles, CopySummary, StoredFile, UnpackSummary};
pub use attachments::AttachmentRepo;
pub use autonomy::AutonomyRepo;
pub use backup_store::{BackupInfo, BackupList, BackupReason, BackupStore, RestoreOutcome};
pub use changesets::ChangesetRepo;
pub use code_indexer::CodeIndexer;
pub use code_map::CodeMapRepo;
pub use command_history::{
    COMMAND_HISTORY_KEEP, COMMAND_HISTORY_MAX_AGE, CommandHistoryRepo, RunSample,
};
pub use command_journal::CommandJournalRepo;
pub use commands::{
    CommandLimits, CommandRunner, MemoryPolicy, ProgressParser, ProgressParsers, RunningProcess,
    SystemLoad, SystemMonitor,
};
pub use context_snapshots::{ContextSnapshot, ContextSnapshotRepo};
pub use delivery::{MessageDeliverer, NoopDeliverer};
pub use doctor::{DoctorReport, ToolHealth};
pub use embedder::{EmbedMode, EmbedModel, Embedder, EmbedderStatus};
pub use env_guard::{EnvDenyStyle, EnvGuardFiles, EnvGuardOutcome};
pub use event_log::EventLog;
pub use folder_scan::{DetectedRepo, FolderScan, FolderScanner};
pub use forge::{ForgeClient, ForgeLinkRepo};
pub use forge_types::{
    ForgeAccount, ForgeAuth, ForgeCheck, ForgeCheckRef, ForgeCi, ForgeIssue, ForgePr, ForgeThread,
    MergeResult, NewPullRequest,
};
pub use gate::{CompletionGate, GateFailure};
pub use git_setup::{GitInstall, GitSetup, GitSetupPort, validate_identity};
pub use launch_mcp::{LaunchMcpServer, LaunchTransport};
pub use launch_prep::{LaunchPrep, NoopLaunchPrep};
pub use limit_timers::{LimitState, LimitTimerRepo};
pub use mcp_access::{McpAccess, McpToolset};
pub use memory::{MemoryRepo, RecordFilter};
pub use merge_queue::MergeQueueRepo;
pub use model_catalog::{
    ModelCatalogRepo, ModelCatalogSource, ModelDiscovery, StoredModelCatalog, Timestamp,
};
pub use onboarding::{OnboardingRepo, OnboardingRun, RepoDetector};
pub use output_bytes::{OutputBytes, OutputBytesFilter, OutputBytesRepo, OutputRunRef};
pub use plan::PlanRepo;
pub use preview::{
    AgentRoot, AgentRoots, ListeningPorts, ListeningSocket, PreviewRepo, ProcessInfo,
    ScreenshotLink, ScreenshotTaker,
};
pub use processes::{
    OutputMode, PROCESS_OUTPUT_CAP, PipedProcess, ProcessOutput, ProcessSpawner, ProcessSpec,
    StdinMode,
};
pub use project_assets::ProjectAssets;
pub use prompt_input::{PromptInput, SteerOutcome};
pub use prompt_queue::PromptQueueRepo;
pub use provider_auth::{ProviderAuth, SignInStart, UrlOpener};
pub use provider_install::{
    Artifact, ArtifactFetcher, CancelFlag, InstallPlan, InstallPlanner, Unpack, Verify,
    validate_version,
};
pub use provider_setup::{
    AccountLabel, AdapterDownload, AuthMethod, BinarySource, InstallProgress, InstallStep,
    ProviderSetup, ProviderSetupState, ProviderSetupStatus, SecretStore, SetupFix, SetupProblem,
    SignInProgress,
};
pub use questions::QuestionRepo;
pub use remote::{DeviceCrypto, PairedClientRepo, RemoteAuditRepo};
pub use repo_files::RepoFiles;
pub use reports::{FeedRepo, ReportRepo};
pub use repos::{
    AgentChange, AgentRepo, MessageRepo, PermissionRepo, ProjectIdentityUndoRepo, ProjectRepo,
    TaskRepo,
};
pub use resources::{
    BackgroundGate, DeviceProfile, HostFacts, HostProbe, IndexPace, LimitsMode, PauseReason,
    ProfileSource, ResourceBudget, ResourceView, StoredResources,
};
pub use reviews::ReviewRepo;
pub use rules::{RuleBatchRow, RuleRepo};
pub use run_log::{
    RUN_LOG_FLUSH_BYTES, RUN_LOG_FLUSH_INTERVAL, RUN_LOG_MAX_AGE_DAYS, RUN_LOG_MAX_BYTES,
    RUN_LOG_MAX_PER_PROJECT, RUN_LOG_TAIL_BYTES, RunLogLine, RunLogSize, RunLogStore, RunLogWriter,
    TRUNCATED_MIDDLE_MARKER, search_numbered_lines,
};
pub use search_index::{SearchIndex, TRIVIAL_SYMBOL_MAX_CHARS, wants_vector};
pub use secrets::SecretRepo;
pub use sessions::{
    LiveCap, MAX_IDLE_MINUTES, MAX_LIVE_CAP, PromptDelivery, QueuedKind, QueuedStartView,
    SessionPolicy, SessionSlotsView,
};
pub use settings_repo::{SettingsRepo, StoredSettings};
pub use skill_files::{ImportedSkill, SkillFiles, SkillText};
pub use storage::{
    RepoDefaultBranch, ScanSnapshot, ScannedNode, ServingAgents, StorageMarks, StorageScanner,
    WorktreeUse,
};
pub use summaries::SummaryRepo;
pub use summarizer::{Summarizer, SummaryRequest};
pub use system::{Clock, IdGen};
pub use templates::{PlaceholderScrubber, StoredSource, StoredTemplate, TemplateRepo};
pub use tooling::ToolingRepo;
pub use transfer::{ResolvedPath, TransferFiles, UploadRecord, UploadRepo, ZipSummary};
pub use update::{
    CannotInstall, DownloadProgress, InstallMode, InstallRefusal, RECORD_FORMAT, RecordPhase,
    ReleaseCandidate, ReleaseFeed, ResumeEntry, StagedUpdate, StoredUpdate, UpdateInstaller,
    UpdateRecord, UpdateSettings, UpdateSettingsStore, UpdateStateFile,
};
pub use usage::{TaskModelTokens, UsageFilter, UsageRepo};
pub use user_presence::{UserPresence, UserPresenceOutcome};
pub use workspace::{
    BranchReview, Checkpoint, CheckpointList, FileChange, HandInHead, HeldRule, HeldWork,
    MergeOutcome, MissingCommit, RepoGitStatus, SnapshotCheckout, SyncOutcome, UnsavedWork,
    Workspace, WorktreeRemoval,
};
pub use workspace_types::{AdvanceOutcome, CandidateOutcome, PushAuth, PushOutcome};
