//! Application services (one per aggregate).

mod account_usage_refresh;
mod agent;
mod agent_worktree;
mod attachment;
mod autonomy;
mod changeset;
mod checkpoint;
mod commands;
mod context;
mod coordinator;
mod coordinator_note;
mod data;
mod feed;
mod forge;
mod hand_in;
mod held;
mod limit;
mod lookup;
mod mailbox;
mod mailbox_notifier;
mod memory;
mod merge_queue;
mod model_catalog;
mod notice_limit;
mod notify;
mod onboarding;
mod overlap;
mod panic;
mod plan;
mod preview;
mod project;
mod provider_setup;
mod question;
mod remote;
mod report;
mod resources;
mod review;
mod reviewer;
mod rules;
mod secrets;
mod sessions;
mod settings;
mod single_flight;
mod stats;
mod storage;
mod task;
mod templates;
mod timeline;
mod tooling;
mod transfer;
mod update;
mod usage;

pub use account_usage_refresh::AccountUsageRefresher;
pub use agent::{
    ActivityCommand, ActivityTask, ActivityToolCall, AgentActivity, AgentRemoval, AgentService,
    PauseAll, ReleasedCheckout, RepoSyncOutcome, UPDATE_RESUME_PROMPT, UnsavedCheckout,
    UpdateResume, build_agent_graph, is_busy_status,
};
pub(crate) use attachment::append_path_fallback;
pub use attachment::{
    ATTACHMENT_MAX_BYTES, AttachmentService, CopySummary, UnpackedAttachment,
    append_prompt_fallback, format_human_size,
};
pub use autonomy::{AutonomyService, AutonomySnapshot};
pub use changeset::{
    ChangesetBrief, ChangesetService, ChangesetTargets, MySettings, PlanSlot, ProjectSettingsView,
    RepoView, RoleModelSource, RoleModelView, RuleCounts, SecretNameView, SecretProposal,
    SettingsSection,
};
pub use checkpoint::{
    CheckpointService, CheckpointTarget, RepoCheckpoints, RollbackOutcome, TaskCheckpoints,
};
pub use commands::{
    CommandDeps, CommandFilter, CommandLimits, CommandService, GuardOutcome, GuardState,
    MemoryPolicy, RunCommandRequest, StopAllCommands, admit, guard_decision, result_prompt,
};
pub use context::{ContextService, STATE_BUDGET};
pub use coordinator::CoordinatorService;
pub use data::{
    ArchiveDeps, ArchivePreview, DEFAULT_KEEP_DAILY, DataService, ENTITY_VERSION, ExportReport,
    ExportRequest, ExportSelection, FormatUpgrade, ImportChoice, ImportMode, ImportProgress,
    ImportProgressFn, ImportReport, ImportRequest, KEEP_DAILY_MAX, KEEP_DAILY_MIN, ProjectExport,
    ProjectImportReport, ProjectOutcome, ProjectPreview, RepoChoice, RepoOutcome, RepoPreview,
    RepoReport, RepoSelection, UpgradeStep, run_chain, steps_for, upgrade_row,
};
pub use forge::{ForgeClients, ForgeService, next_wait};
pub use limit::{
    BACKOFF_MINUTES, CONTINUE_PROMPT, Delay, FOLLOW_UP_GAP, InstantDelay, LimitService,
    RESET_GRACE, RecordingDelay, TokioDelay,
};
pub use mailbox::{
    DeliveryPolicy, MESSAGE_REPLY_CAP, MailboxService, MessageDraft, subject_repeats_body,
};
pub use mailbox_notifier::MailboxNotifier;
pub use memory::{
    AgentSummarizer, IndexReport, MemoryDeps, MemoryHitView, MemorySearchPage, MemoryService,
    MemoryStatus, RRF_K, RecordMeta, ScoredChunk, SemanticModelInfo, SemanticSearchStatus,
    apply_boosts, filter_live, rrf_merge,
};
pub use merge_queue::{MergeQueueService, QueuedRepo};
pub use model_catalog::{CATALOG_STALE_AFTER, ModelCatalogService, ModelCatalogView};
pub use notify::{
    EnabledKinds, EventChannel, MemoryNotifyPrefs, Notice, NoticeKind, NotifyChannel,
    NotifyPrefsStore, NotifyService,
};
pub use onboarding::{Onboarding, OnboardingService};
pub use overlap::{Overlap, OverlapService};
pub use panic::{PanicPreview, PanicReport, PanicService};
pub use plan::{
    ImportedIds, MAX_IMPORT_FILES, MAX_MISMATCHES, NodeDetail, NodeView, PhaseDetail, PhaseView,
    PlanImportOutcome, PlanImportRequest, PlanImportService, PlanMismatch, PlanOverview,
    PlanService, ProgressReport, TaskBrief, TaskPlanInput,
};
pub use preview::{
    AgentRootsFromAgents, DEFAULT_SIZE, DEFAULT_WAIT_MS, Exclusions, IDLE_INTERVAL, PreviewPorts,
    PreviewServer, PreviewService, ScreenshotPorts, ScreenshotRequest, ServerState,
    WATCHED_INTERVAL,
};
pub use project::{EditOrigin, NewProject, ProjectService};
pub use provider_setup::{
    ADAPTER_ONLY_DIR, ProviderAuthPorts, ProviderInstallPorts, ProviderSetupService,
    download_adapter,
};
pub use question::{
    AnswerOutcome, AskResult, AskUserOutcome, AskedUser, OpenQuestion, QuestionPolicy,
    QuestionService, SaveAs, UserQuestion, WAITING_REPLY_CONTEXT, final_question,
};
pub use remote::{
    Challenge, CreatedCode, DeviceSession, PairAccepted, PairError, RemoteAccessService,
    RemoteAudit, Unauthorized,
};
pub use report::{CompleteArgs, Completion, ReportService};
pub use resources::{
    DiskLevel, IndexPlan, ResourceGovernor, auto_live_cap, background_gate, derive_budget,
    derived_limits, detect_profile,
};
pub use review::{
    ApproveOutcome, CancelledTask, EditedTask, OpenedPr, RepoFiles, RepoMerge, RepoReview,
    ReviewService, ReviewTarget, TaskReview,
};
pub use reviewer::{ReviewSubmit, ReviewerService};
pub use rules::{
    ImportPreview, ImportPreviewItem, ImportSource, RuleBatchInfo, RuleDecision, RuleFilter,
    RuleGate, RuleInput, RulePairIssue, RuleReview, RuleReviewResult, RuleSelection, RuleSelector,
    RuleUndoOutcome, RuleView, RulesService, rule_issue_line,
};
pub use secrets::{
    NewSecret, RedactingEventLog, RedactingFeedRepo, RedactingMemoryRepo, RedactingReportRepo,
    ResolvedSecrets, SecretOutcome, SecretRedaction, SecretRequest, SecretsService,
};
pub use sessions::{SessionPorts, SessionService};
pub use settings::{SettingsService, resolve_model};
pub use single_flight::SingleFlight;
pub use stats::StatsService;
pub use storage::{BuildOutput, LastAutoCleanup, StorageDeps, StorageService, resolve_zone};
pub use task::TaskService;
pub use templates::{
    ChangeOp, ItemKind, STARTER_PREFIX, TEMPLATE_EXTENSION, TEMPLATE_FILE_NAME, TEMPLATE_FORMAT,
    Template, TemplateApplyReport, TemplateChange, TemplateCounts, TemplateDeps, TemplateDoc,
    TemplateFile, TemplateOrigin, TemplatePreview, TemplateRole, TemplateRule, TemplateService,
    TemplateSkill, TemplateSource, TemplateSummary,
};
pub use timeline::{TaskTimeline, TimelineEntry, TimelineLane, TimelineRef, TimelineService};
pub use tooling::{
    CatalogEntry, EnvBindingView, LaunchServers, LaunchSkillRef, McpRequest, McpServerView,
    ParsedServer, SkillView, ToolingService, TransportView, list_catalog, parse_mcp_json,
    project_skills_root,
};
pub use transfer::{
    CHUNK_BYTES, DownloadChunk, DownloadInfo, DownloadSource, TransferService, UPLOAD_MAX_BYTES,
    UploadState,
};
pub use update::{
    CHECK_INTERVAL_SECS, IDLE_BEFORE_APPLY_SECS, MAX_ATTEMPTS, StartupAction, UpdateOutcome,
    UpdatePhase, UpdatePorts, UpdateProgress, UpdateResult, UpdateService, UpdateStatus,
    VersionCompare, mark_rolled_back, on_startup, on_store_failure,
};
pub use usage::{BudgetInput, UsageService, UsageSummary, event_tokens};

/// Locks a mutex, recovering from poison instead of panicking.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
