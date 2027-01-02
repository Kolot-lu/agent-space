//! Re-exports of wire DTOs mirrored from the domain shape.

mod account_usage;
mod agent;
mod archive;
mod attachment;
mod autonomy;
mod backup;
mod changesets;
mod command;
mod context;
mod daemon_run;
mod doctor;
mod folders;
mod forge;
mod git_setup;
mod limit;
mod memory;
mod memory_records;
mod merge_queue;
mod message;
mod notify;
mod overlap;
mod permission;
mod plan;
mod preview;
mod project;
mod project_move;
mod provider_setup;
mod questions;
mod queued_prompt;
mod remote;
mod report;
mod resources;
mod reviewer;
mod rules;
mod secrets;
mod sessions;
mod settings;
mod stats;
mod storage;
mod task;
mod task_pr;
mod task_queued;
mod task_timeline;
mod templates;
mod timeline;
mod tooling;
mod transfer;
mod update;
mod usage;

pub use account_usage::{
    AccountUsageDto, UsageMeterDto, UsageMeterKind, UsageMeterStatus, UsagePoolDto, UsagePoolState,
    UsageSource,
};
pub use agent::{
    Agent, AgentKind, AgentRemoval, AgentStatus, AgentWorkspace, ContextUsage, ModelChoice,
    PermissionMode, RepoCheckout, TokenUsage, UnsavedCheckout,
};
pub use archive::{
    ArchiveOptions, ArchiveOrigin, ArchivePreview, EntityCount, ExportReport, ExportedProject,
    FormatUpgrade, ImportChoice, ImportMode, ImportReport, ProjectImportReport, ProjectOutcome,
    ProjectPreview, RepoChoice, RepoOutcome, RepoPreview, RepoReport, RepoSelection,
};
pub use attachment::{AttachmentDto, AttachmentKind};
pub use autonomy::{AutonomyMode, AutonomyPolicy, AutonomyState, AutonomyStopReason, Budget};
pub use backup::{BackupInfo, BackupList, BackupReason, RestoreOutcome};
pub use changesets::{
    ChangeAuthorDto, ChangeItemDto, ChangeKindDto, ChangesetBriefDto, ChangesetDto, EnvBindingDto,
    ImportMismatchDto, ImportPlanSummaryDto, ItemStatusDto, McpServerInputDto, McpTransportDto,
    OnboardingEnvFileDto, OnboardingEnvSkipReasonDto, OnboardingFindingsDto, OnboardingIconDto,
    OnboardingIconFormatDto, OnboardingPlanFileDto, OnboardingRuleFileDto, OnboardingRunDto,
    OnboardingStackItemDto, OnboardingStackKindDto, ProjectSettingsDto, RepoOnboardingFindingsDto,
    RepoSettingsViewDto, RoleFilterDto, RoleModelSourceDto, RoleModelViewDto, RuleCountsDto,
    SecretNameViewDto, SettingsAutonomyDto, SettingsSectionDto, SkillInputDto, SkillSourceDto,
};
pub use command::{
    CommandClass, CommandLimits, CommandOrigin, CommandProgress, CommandRun, CommandStatus, Killer,
    MemoryPolicy, QueueReason, SystemLoad, SystemLoadSnapshot, WaitMode,
};
pub use context::{
    PackItemView, PackSectionKind, PackSectionView, PackSourceView, TaskContextKind,
    TaskContextView,
};
pub use daemon_run::{DaemonStartedBy, PendingWork};
pub use doctor::{DoctorReport, ProviderCheck, ToolCheck};
pub use folders::DirEntryDto;
pub use forge::{
    ForgeAccountDto, ForgeCiDto, ForgeConnectionDto, ForgeKindDto, ForgeLinkDto, ForgeLinkKindDto,
    ForgeMappedFrom, ForgeMergeOptionsDto, ForgePrState, ForgeRepoDto, ForgeRepoMapDto,
    ForgeSettingsDto, ForgeViewDto,
};
pub use git_setup::{GitInstallDto, GitSetupDto};
pub use limit::LimitState;
pub use memory::{EmbedderState, MemoryStatus, SemanticModelInfo, SemanticSearchStatus};
pub use memory_records::{
    KindCount, MemoryHit, MemoryKind, MemoryRecordView, MemorySearchView, RecordStatus,
    RecordVersion, SearchKind, SearchMode,
};
pub use merge_queue::{MergeCheckDto, MergeEntryDto, MergeFailureDto, MergeStepDto};
pub use message::{Message, MessageKind, MessagePageDto, MessageTargetDto, Recipient, Sender};
pub use notify::{NoticeDto, NoticeKindDto, NotifyEventDto};
pub use overlap::Overlap;
pub use permission::{
    Answerer, PermissionOption, PermissionOptionKind, PermissionRequest, PermissionStatus,
};
pub use plan::{
    Confidence, EdgeKind, Estimate, Forecast, NodeBox, NodeDetail, NodeStatus, NodeView,
    PhaseDetail, PhaseView, PlanCrumb, PlanDecision, PlanDeleted, PlanEdge, PlanLayout, PlanNode,
    PlanNodeInput, PlanNodeKind, PlanOverview, PlanPath, PlanPhase, PlanPhaseInput, Progress,
    ProgressReport, Reconciliation, SourceRef, TaskBrief, TaskSize,
};
pub use preview::{BindScopeDto, PreviewServerDto, ServerKindDto, ServerStateDto};
pub use project::{
    DetectedRepo, FolderScan, IconColor, IsolationMode, Project, ProjectIcon, ProjectIconInput,
    ProjectRepo, RepoAccess,
};
pub use project_move::{
    MOVE_FORMAT_VERSION, MoveAgentRef, MoveBlocker, MoveBusy, MoveCheckout, MoveCheckoutKind,
    MoveDevice, MoveFileDto, MoveImportReport, MoveJobDto, MoveMode, MovePreflight,
    MoveProviderNeed, MoveProviderState, MoveRepoCheck, MoveRepoTarget, MoveStep, MoveTargetCheck,
    ProjectMovedDto, RemoteAccess, UnpushedBranch,
};
pub use provider_setup::{
    AccountLabel, AdapterDownload, AuthMethod, BinarySource, InstallProgress, InstallStep,
    ProviderBinary, ProviderSetupState, ProviderSetupStatus, SetupFix, SetupProblem,
    SignInProgress,
};
pub use questions::{
    AnswerSourceDto, QuestionAnswerDto, QuestionDto, QuestionOptionDto, QuestionStatusDto,
    SaveAsDto,
};
pub use queued_prompt::QueuedPromptDto;
pub use remote::{
    AuditOutcomeDto, DevicePermission, PairedClientDto, PairingCodeDto, RemoteAuditDto,
};
pub use report::{FeedEntryDto, FeedKind, ReportDto, ReportOutcome};
pub use resources::{
    BackgroundGate, DeviceProfile, HostFacts, IndexPace, LimitsMode, PauseReason, ProfileSource,
    ResourceBudget, ResourceView,
};
pub use reviewer::{
    FindingSeverityDto, ReviewFindingDto, ReviewStateDto, ReviewVerdictDto, ReviewerPolicyDto,
    TaskReviewRecordDto,
};
pub use rules::{
    CheckKind, RuleBatch, RuleCheck, RuleExportFile, RuleFileFormat, RuleImportCandidate,
    RuleImportPreview, RuleImportSource, RuleInput, RuleIssue, RuleIssueKind, RulePairIssue,
    RuleScope, RuleSource, RuleView, StaleReason, StaleRule,
};
pub use secrets::{
    EnvImportItemDto, RepoStatusDto, SecretDto, SecretScopeDto, SecretUseDto, SecretUseOutcomeDto,
};
pub use sessions::{
    LiveCap, PromptDelivery, QueuedStart, QueuedStartKind, SessionPolicy, SessionSlots,
};
pub use settings::{
    ModelDefaults, ModelOption, ModelSettings, ProviderAvailability, ProviderInfo, RoleModel,
};
pub use stats::{ModelHintDto, ModelStatsDto, ModelStatsRowDto, SizeDurationsDto, StatsWindowDto};
pub use storage::{
    AutoCleanup, BuildOutput, CleanupAll, CleanupOutcome, CleanupRequest, DiskLevel, KeepReason,
    KeptItem, StorageClass, StorageDisk, StorageItem, StorageItemKind, StorageReport,
};
pub use task::{
    BranchReview, Checkpoint, CheckpointList, CheckpointTarget, FileChange, RepoCheckpoints,
    RepoFiles, RepoMerge, RepoReview, ResumeStatus, ReviewTarget, RollbackOutcome, Task,
    TaskCancellation, TaskCheckpoints, TaskDecision, TaskEdit, TaskLink, TaskLinkKind, TaskReview,
    TaskSpec, TaskStatus,
};
pub use task_pr::{ApproveOutcome, OpenedPrDto};
pub use task_queued::QueuedRepoDto;
pub use task_timeline::{TaskTimeline, TimelineEntry, TimelineLane, TimelineRef};
pub use templates::{
    TemplateApplyReportDto, TemplateAutonomyDto, TemplateChangeDto, TemplateChangeOpDto,
    TemplateCountsDto, TemplateDto, TemplateItemKindDto, TemplateOriginDto, TemplatePreviewDto,
    TemplateRoleDto, TemplateRuleDto, TemplateServerDto, TemplateSkillDto, TemplateSourceDto,
    TemplateSummaryDto,
};
pub use timeline::{
    AgentEvent, AgentEventKind, PlanEntry, PlanEntryStatus, SleepReason, StopReason,
    ToolCallStatus, ToolKind,
};
pub use tooling::{
    McpBindingWriteDto, McpCatalogEntryDto, McpJsonParseDto, McpParsedServerDto,
    McpServerSourceDto, McpServerViewDto, McpServerWriteDto, McpTransportWriteDto, SkillViewDto,
};
pub use transfer::{DownloadDto, DownloadSource, UploadDto};
pub use update::{
    CannotInstall, InstallMode, UpdateOutcome, UpdatePhase, UpdateProgress, UpdateResult,
    UpdateSettings, UpdateStatus,
};
pub use usage::{
    BudgetInputDto, BudgetLevelDto, BudgetPeriodDto, BudgetScopeDto, BudgetStatusDto,
    DailyTokensDto, TokenBudgetDto, UsageGroupDto, UsageRowDto, UsageSummaryDto, UsageWindowDto,
};
