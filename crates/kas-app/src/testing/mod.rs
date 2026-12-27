//! In-memory fakes and generic port suites (feature `testing`).

mod account_usage;
mod agent;
mod attachment_files;
mod backup_store;
mod commands;
mod context;
mod delivery;
mod deps;
mod device_crypto;
mod env_guard;
mod event_log;
mod folder_scan;
mod forge;
mod forge_client;
mod forge_samples;
mod git_setup;
mod repo_cloner;
pub use forge_samples::{sample_ci, sample_thread};
mod gate;
mod host;
mod limits;
mod mcp_access;
pub mod memory;
mod model_catalog;
mod named;
mod preview;
mod project_assets;
mod provider_auth;
mod provider_install;
mod provider_setup;
mod repo_detector;
mod repos;
mod secrets;
mod secrets_locked;
mod service_fx;
mod settings_fx;
mod skill_files;
mod skill_folder;
mod storage;
mod stubs;
pub mod suites;
mod system;
mod transfer_files;
mod update;
mod user_presence;
mod util;

pub use account_usage::{ClaudeConnected, CountingUsageProbe, sample_account_usage};
pub use agent::{FakeConnector, FakeSession, FakeSessionRecord, FakeWorkspace, PushCall};
pub use attachment_files::FakeAttachmentFiles;
pub use backup_store::FakeBackupStore;
pub use commands::{
    FakeCommandRunner, FakeProcess, FakeProcessScript, FakeProcessSpawner, FakeProgressParser,
    FakeProgressParsers, FakeRunLogStore, FakeSystemMonitor,
};
pub use context::fake_context_service;
pub use delivery::RecordingDeliverer;
pub use deps::{
    main_repo, mark_bare_git_committed, memory_deps, memory_deps_with_mcp, monogram_new_project,
    rejecting_memory_deps, sample_model, sample_worker, spawn_sample_worker, write_bare_git_dir,
};
pub use device_crypto::FakeDeviceCrypto;
pub use env_guard::{EnvGuardCall, FakeEnvGuardFiles};
pub use event_log::InMemoryEventLog;
pub use folder_scan::FakeFolderScanner;
pub use forge::FakeForge;
pub use gate::FakeCompletionGate;
pub use git_setup::FakeGitSetup;
pub use host::{FakeHostProbe, auto_governor, auto_governor_on, manual_governor};
pub use limits::{force_waiting_limit, utc_limit_service};
pub use mcp_access::{FakeMcpAccess, IssuedCredential};
pub use memory::{
    FakeCodeIndexer, FakeEmbedder, FakeRepoFiles, FakeSummarizer, InMemoryCodeMapRepo,
    InMemoryMemoryRepo, InMemorySearchIndex, InMemorySummaryRepo, MemoryFakes, save_plan_node,
    save_plan_phase, save_plan_task,
};
pub use model_catalog::{FakeModelCatalogRepo, FakeModelDiscovery};
pub use named::{assign_and_start, create_titled_task, save_named_agent};
pub use preview::{FakeAgentRoots, FakeListening, FakeProcesses, FakeScreenshotTaker};
pub use project_assets::FakeProjectAssets;
pub use provider_auth::{FakeProviderAuth, FakeSignInScript, RecordingUrlOpener};
pub use provider_install::{FakeArtifactFetcher, FakeFetchScript, FakeInstallPlanner, sample_plan};
pub use provider_setup::ScriptedProviderSetup;
pub use repo_cloner::FakeRepoCloner;
pub use repo_detector::FakeRepoDetector;
pub use repos::InMemoryPromptQueueRepo;
pub use repos::{
    FakeChangesetRepo, FakeContextSnapshotRepo, FakeForgeLinkRepo, FakeMergeQueueRepo,
    FakeOnboardingRepo, FakeOutputBytesRepo, FakePlanRepo, FakeQuestionRepo, FakeReviewRepo,
    FakeRuleRepo, FakeScrubber, FakeSecretRepo, FakeSettingsRepo, FakeTemplateRepo,
    FakeToolingRepo, FakeUsageRepo, InMemoryAccountUsageRepo, InMemoryAgentRepo,
    InMemoryAttachmentRepo, InMemoryAutonomyRepo, InMemoryFeedRepo, InMemoryIdentityUndoRepo,
    InMemoryLimitTimerRepo, InMemoryMessageRepo, InMemoryPermissionRepo, InMemoryPreviewRepo,
    InMemoryProjectDataLinks, InMemoryProjectRepo, InMemoryReportRepo, InMemoryTaskRepo,
    InMemoryUploadRepo,
};
pub use repos::{FakePairedClientRepo, FakeRemoteAuditRepo};
pub use repos::{InMemoryCommandHistory, InMemoryCommandJournal};
pub use secrets::{InMemorySecretStore, RejectingSecretStore};
pub use secrets_locked::LockedSecretStore;
pub use service_fx::{ServiceBundle, service_bundle};
pub use settings_fx::{
    allowed_connector, autonomy_service, autonomy_with_notes, deps_with_connector, load_settings,
    memory_and_rules, secrets_service, secrets_service_with_vault, tooling_on_fakes,
    tooling_service, tooling_service_at, two_named_projects,
};
pub use skill_files::FakeSkillFiles;
pub use skill_folder::write_skill_folder;
pub use storage::{FakeStorageScanner, InMemoryStorageMarks, scanned};
pub use stubs::{RejectingConnector, RejectingWorkspace};
pub use system::{FixedClock, RecordingEventBus, SequentialIdGen};
pub use transfer_files::FakeTransferFiles;
pub use update::{FakeInstaller, FakeReleaseFeed, FakeStateFile, FakeUpdateSettings, UpdateLog};
pub use user_presence::FakeUserPresence;
