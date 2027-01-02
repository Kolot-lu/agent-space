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
pub mod scope;
pub mod services;
#[cfg(feature = "testing")]
pub mod testing;
mod unix_secs;

pub use deps::Deps;
pub use error::{AppError, AppResult, provider_not_supported_yet};
pub use events::{AppEvent, BroadcastEventBus, EventBus, EventStream};
pub use ports::CommandJournalRepo;
pub use ports::RepoGitStatus;
pub use ports::{
    ARCHIVE_FORMAT, ARCHIVE_FORMAT_VERSION, ArchiveManifest, ArchiveOptions, ArchiveOrigin,
    ArchivePlan, ArchiveProject, ArchiveSink, ArchiveSource, ArchiveUnpacker, EntityEntry,
    ExportProgress, MANIFEST_FILE, ManifestProject, ProgressFn, ProjectScan, UnpackedArchive,
};
pub use ports::{
    AccountLabel, AccountUsageProbe, AccountUsageRepo, AdapterDownload, AgentChange,
    AgentConnector, AgentRepo, AgentSession, Artifact, ArtifactFetcher, AttachmentFiles,
    AttachmentRepo, AuthMethod, AutonomyRepo, BackgroundGate, BackupInfo, BackupList, BackupReason,
    BackupStore, BinarySource, BranchReview, CancelFlag, ChangesetRepo, Checkpoint, CheckpointList,
    Clock, CommandRunner, CompletionGate, ConnectedProviders, ContextSnapshot, ContextSnapshotRepo,
    CopySummary, DetectedRepo, DeviceProfile, DoctorReport, EnvDenyStyle, EnvGuardFiles,
    EnvGuardOutcome, EventLog, EventSink, FeedRepo, FileChange, FolderScan, FolderScanner,
    ForgeAccount, ForgeAuth, ForgeCheck, ForgeCheckRef, ForgeCi, ForgeClient, ForgeIssue,
    ForgeLinkRepo, ForgePr, ForgeThread, GateFailure, HandInHead, HeldRule, HeldWork, HostFacts,
    HostProbe, IdGen, ImportedSkill, IndexPace, InstallPlan, InstallPlanner, InstallProgress,
    InstallStep, LaunchMcpServer, LaunchPrep, LaunchSpec, LaunchTransport, LimitState,
    LimitTimerRepo, LimitsMode, McpAccess, McpEndpoint, McpToolset, MergeOutcome, MergeQueueRepo,
    MergeResult, MessageDeliverer, MessageRepo, MissingCommit, ModelCatalogRepo,
    ModelCatalogSource, ModelDiscovery, ModelOption, NewPullRequest, NoopDeliverer, NoopLaunchPrep,
    OWN_MCP_SERVER, OnboardingRepo, PauseReason, PermissionPrompt, PermissionRepo, ProcessEnv,
    ProfileSource, ProgressParser, ProgressParsers, ProjectAssets, ProjectIdentityUndoRepo,
    ProjectRepo, PromptAttachment, PromptInput, ProviderAuth, ProviderAvailability, ProviderHealth,
    ProviderInfo, ProviderSetup, ProviderSetupState, ProviderSetupStatus, PushAuth, PushOutcome,
    QuestionRepo, RUN_LOG_FLUSH_BYTES, RUN_LOG_FLUSH_INTERVAL, RUN_LOG_MAX_AGE_DAYS,
    RUN_LOG_MAX_BYTES, RUN_LOG_MAX_PER_PROJECT, RUN_LOG_TAIL_BYTES, RepoDefaultBranch,
    RepoDetector, ReportRepo, ResourceBudget, ResourceView, RestoreOutcome, ReviewRepo, RunLogLine,
    RunLogSize, RunLogStore, RunLogWriter, RunningProcess, ScanSnapshot, ScannedNode, SecretRepo,
    SecretStore, ServingAgents, SettingsRepo, SetupFix, SetupProblem, SignInProgress, SignInStart,
    SkillFiles, SkillText, SnapshotCheckout, StorageMarks, StorageScanner, StoredFile,
    StoredModelCatalog, StoredResources, StoredSettings, SyncOutcome, SystemLoad, SystemMonitor,
    TRUNCATED_MIDDLE_MARKER, TaskModelTokens, TaskRepo, Timestamp, ToolHealth, Unpack,
    UnpackSummary, UnsavedWork, UrlOpener, UsageFilter, UsageRepo, UserPresence,
    UserPresenceOutcome, Verify, Workspace, WorktreeRemoval, WorktreeUse, search_numbered_lines,
    validate_version,
};
pub use ports::{AdvanceOutcome, CandidateOutcome};
pub use ports::{AgentRoot, AgentRoots, ListeningPorts, ListeningSocket, ProcessInfo};
pub use ports::{COMMAND_HISTORY_KEEP, COMMAND_HISTORY_MAX_AGE, CommandHistoryRepo, RunSample};
pub use ports::{
    CannotInstall, DownloadProgress, InstallMode, InstallRefusal, RECORD_FORMAT, RecordPhase,
    ReleaseCandidate, ReleaseFeed, ResumeEntry, StagedUpdate, StoredUpdate, UpdateInstaller,
    UpdateRecord, UpdateSettings, UpdateSettingsStore, UpdateStateFile,
};
pub use ports::{DeviceCrypto, PairedClientRepo, RemoteAuditRepo};
pub use ports::{GitInstall, GitSetup, GitSetupPort, validate_identity};
pub use ports::{
    LiveCap, MAX_IDLE_MINUTES, MAX_LIVE_CAP, PromptDelivery, QueuedKind, QueuedStartView,
    SessionPolicy, SessionSlotsView,
};
pub use ports::{OutputBytes, OutputBytesFilter, OutputBytesRepo, OutputRunRef};
pub use ports::{
    OutputMode, PROCESS_OUTPUT_CAP, PipedProcess, ProcessOutput, ProcessSpawner, ProcessSpec,
    StdinMode,
};
pub use ports::{PlaceholderScrubber, StoredSource, StoredTemplate, TemplateRepo};
pub use ports::{PreviewRepo, ScreenshotLink, ScreenshotTaker};
pub use ports::{PromptQueueRepo, SteerOutcome};
pub use ports::{ResolvedPath, TransferFiles, UploadRecord, UploadRepo, ZipSummary};
pub use prompts::{COORDINATOR as COORDINATOR_PROMPT, INBOX as INBOX_PROMPT};
pub use scope::{ProjectScope, Scoped};
pub use services::{
    ADAPTER_ONLY_DIR, ATTACHMENT_MAX_BYTES, AccountUsageRefresher, ActivityCommand, ActivityTask,
    ActivityToolCall, AgentActivity, AgentRemoval, AgentService, AgentSummarizer, AnswerOutcome,
    ApproveOutcome, ArchiveDeps, ArchivePreview, AskResult, AskUserOutcome, AskedUser,
    AttachmentService, AutonomyService, AutonomySnapshot, BACKOFF_MINUTES, BudgetInput,
    BuildOutput, CONTINUE_PROMPT, CancelledTask, CatalogEntry, ChangesetBrief, ChangesetService,
    ChangesetTargets, CheckpointService, CheckpointTarget, CommandDeps, CommandFilter,
    CommandLimits, CommandService, CompleteArgs, Completion, ContextService, CoordinatorService,
    DEFAULT_KEEP_DAILY, DataService, Delay, DeliveryPolicy, DiskLevel, ENTITY_VERSION, EditOrigin,
    EditedTask, EnvBindingView, ExportReport, ExportRequest, ExportSelection, FOLLOW_UP_GAP,
    ForgeClients, ForgeService, FormatUpgrade, GuardOutcome, GuardState, ImportChoice, ImportMode,
    ImportPreview, ImportPreviewItem, ImportReport, ImportRequest, ImportSource, ImportedIds,
    IndexPlan, InstantDelay, KEEP_DAILY_MAX, KEEP_DAILY_MIN, LastAutoCleanup, LaunchServers,
    LaunchSkillRef, LimitService, MAX_IMPORT_FILES, MAX_MISMATCHES, MESSAGE_REPLY_CAP,
    MailboxNotifier, MailboxService, McpRequest, McpServerView, MemoryPolicy, MergeQueueService,
    MessageDraft, ModelCatalogService, ModelCatalogView, MySettings, NewProject, NewSecret,
    NodeDetail, NodeView, Onboarding, OnboardingService, OpenQuestion, OpenedPr, Overlap,
    OverlapService, PanicPreview, PanicReport, PanicService, ParsedServer, PauseAll, PhaseDetail,
    PhaseView, PlanImportOutcome, PlanImportRequest, PlanImportService, PlanMismatch, PlanOverview,
    PlanService, PlanSlot, ProgressReport, ProjectExport, ProjectImportReport, ProjectOutcome,
    ProjectPreview, ProjectService, ProjectSettingsView, ProviderAuthPorts, ProviderInstallPorts,
    ProviderSetupService, QuestionPolicy, QuestionService, QueuedRepo, RESET_GRACE, RecordingDelay,
    RedactingEventLog, RedactingFeedRepo, RedactingMemoryRepo, RedactingReportRepo,
    ReleasedCheckout, RepoCheckpoints, RepoChoice, RepoFiles, RepoMerge, RepoOutcome, RepoPreview,
    RepoReport, RepoReview, RepoSelection, RepoSyncOutcome, RepoView, ReportService,
    ResolvedSecrets, ResourceGovernor, ReviewService, ReviewSubmit, ReviewTarget, ReviewerService,
    RoleModelSource, RoleModelView, RollbackOutcome, RuleBatchInfo, RuleCounts, RuleDecision,
    RuleFilter, RuleGate, RuleInput, RulePairIssue, RuleReview, RuleReviewResult, RuleSelection,
    RuleSelector, RuleUndoOutcome, RuleView, RulesService, RunCommandRequest, SaveAs,
    SecretNameView, SecretOutcome, SecretProposal, SecretRedaction, SecretRequest, SecretsService,
    SemanticModelInfo, SemanticSearchStatus, SessionPorts, SessionService, SettingsSection,
    SettingsService, SingleFlight, SkillView, StatsService, StopAllCommands, StorageDeps,
    StorageService, TaskBrief, TaskCheckpoints, TaskPlanInput, TaskReview, TaskService,
    TaskTimeline, TimelineEntry, TimelineLane, TimelineRef, TimelineService, TokioDelay,
    ToolingService, TransportView, UnpackedAttachment, UpgradeStep, UsageService, UsageSummary,
    UserQuestion, WAITING_REPLY_CONTEXT, admit, append_prompt_fallback, background_gate,
    build_agent_graph, derive_budget, derived_limits, detect_profile, download_adapter,
    event_tokens, format_human_size, guard_decision, list_catalog, next_wait, parse_mcp_json,
    project_skills_root, resolve_model, resolve_zone, result_prompt, rule_issue_line, run_chain,
    steps_for, subject_repeats_body, upgrade_row,
};
pub use services::{
    AgentRootsFromAgents, CHUNK_BYTES, DEFAULT_SIZE, DEFAULT_WAIT_MS, DownloadChunk, DownloadInfo,
    DownloadSource, Exclusions, IDLE_INTERVAL, PreviewPorts, PreviewServer, PreviewService,
    ScreenshotPorts, ScreenshotRequest, ServerState, TransferService, UPLOAD_MAX_BYTES,
    UploadState, WATCHED_INTERVAL,
};
pub use services::{
    CHECK_INTERVAL_SECS, IDLE_BEFORE_APPLY_SECS, MAX_ATTEMPTS, StartupAction, UPDATE_RESUME_PROMPT,
    UnsavedCheckout, UpdateOutcome, UpdatePhase, UpdatePorts, UpdateProgress, UpdateResult,
    UpdateResume, UpdateService, UpdateStatus, VersionCompare, is_busy_status, mark_rolled_back,
    on_startup, on_store_failure,
};
pub use services::{
    Challenge, CreatedCode, DeviceSession, PairAccepted, PairError, RemoteAccessService,
    RemoteAudit, Unauthorized,
};
pub use services::{
    ChangeOp, ItemKind, STARTER_PREFIX, TEMPLATE_EXTENSION, TEMPLATE_FILE_NAME, TEMPLATE_FORMAT,
    Template, TemplateApplyReport, TemplateChange, TemplateCounts, TemplateDeps, TemplateDoc,
    TemplateFile, TemplateOrigin, TemplatePreview, TemplateRole, TemplateRule, TemplateService,
    TemplateSkill, TemplateSource, TemplateSummary,
};
pub use services::{
    EnabledKinds, EventChannel, MemoryNotifyPrefs, Notice, NoticeKind, NotifyChannel,
    NotifyPrefsStore, NotifyService,
};
