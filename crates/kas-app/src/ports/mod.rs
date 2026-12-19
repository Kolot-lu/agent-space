//! Application ports: traits that adapters implement.

mod account_usage;
mod agent;
mod attachment_files;
mod attachments;
mod backup_store;
mod commands;
mod delivery;
mod doctor;
mod event_log;
mod folder_scan;
mod launch_prep;
mod limit_timers;
mod mcp_access;
mod model_catalog;
mod project_assets;
mod provider_auth;
mod provider_install;
mod provider_setup;
mod repos;
mod settings_repo;
mod system;
mod workspace;

pub use account_usage::AccountUsageRepo;
pub use agent::{
    AgentConnector, AgentSession, EventSink, LaunchSpec, McpEndpoint, ModelOption, OWN_MCP_SERVER,
    PermissionPrompt, ProcessEnv, PromptAttachment, PromptInput, ProviderAvailability,
    ProviderHealth, ProviderInfo,
};
pub use attachment_files::{AttachmentFiles, StoredFile};
pub use attachments::AttachmentRepo;
pub use backup_store::{BackupInfo, BackupList, BackupReason, BackupStore, RestoreOutcome};
pub use commands::{
    CommandLimits, CommandRunner, MemoryPolicy, ProgressParser, ProgressParsers, RunningProcess,
    SystemLoad, SystemMonitor,
};
pub use delivery::{MessageDeliverer, NoopDeliverer};
pub use doctor::{DoctorReport, ToolHealth};
pub use event_log::EventLog;
pub use folder_scan::{DetectedRepo, FolderScan, FolderScanner};
pub use launch_prep::{LaunchPrep, NoopLaunchPrep};
pub use limit_timers::{LimitState, LimitTimerRepo};
pub use mcp_access::{McpAccess, McpToolset};
pub use model_catalog::{
    ModelCatalogRepo, ModelCatalogSource, ModelDiscovery, StoredModelCatalog, Timestamp,
};
pub use project_assets::ProjectAssets;
pub use provider_auth::{ProviderAuth, SignInStart, UrlOpener};
pub use provider_install::{
    Artifact, ArtifactFetcher, CancelFlag, InstallPlan, InstallPlanner, Unpack, Verify,
    validate_version,
};
pub use provider_setup::{
    AccountLabel, AuthMethod, BinarySource, InstallProgress, InstallStep, ProviderSetup,
    ProviderSetupState, ProviderSetupStatus, SecretStore, SetupProblem, SignInProgress,
};
pub use repos::{
    AgentRepo, MessageRepo, PermissionRepo, ProjectIdentityUndoRepo, ProjectRepo, TaskRepo,
};
pub use settings_repo::{SettingsRepo, StoredSettings};
pub use system::{Clock, IdGen};
pub use workspace::{
    BranchReview, Checkpoint, CheckpointList, FileChange, MergeOutcome, Workspace, WorktreeRemoval,
};
