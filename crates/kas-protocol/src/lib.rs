//! Data types of the UI API (requests, responses, events) shared with the client app.
//!
//! Holds the wire DTOs for the UI API: requests, responses and events. Mapping between
//! application types and these DTOs lives only in `kas-server`. This crate does not talk to the
//! network or own business rules; it is the shared contract for generated client types.

mod command;
mod dto;
mod envelope;
mod error;
mod event;
mod export;
mod ids;
mod maintenance;
mod output;
mod remote;
mod serde_opt;

pub use command::{Command, NewAgent, SensitiveString};
pub use dto::AnswerSourceDto;
pub use dto::DirEntryDto;
pub use dto::QueuedPromptDto;
pub use dto::{
    AccountLabel, AccountUsageDto, AdapterDownload, Agent, AgentEvent, AgentEventKind, AgentKind,
    AgentRemoval, AgentStatus, AgentWorkspace, Answerer, ApproveOutcome, AttachmentDto,
    AttachmentKind, AuditOutcomeDto, AuthMethod, AutoCleanup, AutonomyMode, AutonomyPolicy,
    AutonomyState, AutonomyStopReason, BackgroundGate, BackupInfo, BackupList, BackupReason,
    BinarySource, BindScopeDto, BranchReview, Budget, BuildOutput, CannotInstall, ChangeAuthorDto,
    ChangeItemDto, ChangeKindDto, ChangesetBriefDto, ChangesetDto, CheckKind, Checkpoint,
    CheckpointList, CheckpointTarget, CleanupAll, CleanupOutcome, CleanupRequest, CommandClass,
    CommandLimits, CommandOrigin, CommandProgress, CommandRun, CommandStatus, Confidence,
    ContextUsage, DaemonStartedBy, DetectedRepo, DevicePermission, DeviceProfile, DiskLevel,
    DoctorReport, EdgeKind, EmbedderState, EnvBindingDto, EnvImportItemDto, Estimate, FeedEntryDto,
    FeedKind, FileChange, FindingSeverityDto, FolderScan, Forecast, ForgeAccountDto, ForgeCiDto,
    ForgeConnectionDto, ForgeKindDto, ForgeLinkDto, ForgeLinkKindDto, ForgeMappedFrom,
    ForgeMergeOptionsDto, ForgePrState, ForgeRepoDto, ForgeRepoMapDto, ForgeSettingsDto,
    ForgeViewDto, GitInstallDto, GitSetupDto, HostFacts, IconColor, ImportMismatchDto,
    ImportPlanSummaryDto, IndexPace, InstallMode, InstallProgress, InstallStep, IsolationMode,
    ItemStatusDto, KeepReason, KeptItem, Killer, KindCount, LimitState, LimitsMode,
    McpBindingWriteDto, McpCatalogEntryDto, McpJsonParseDto, McpParsedServerDto, McpServerInputDto,
    McpServerSourceDto, McpServerViewDto, McpServerWriteDto, McpTransportDto, McpTransportWriteDto,
    MemoryHit, MemoryKind, MemoryPolicy, MemoryRecordView, MemorySearchView, MemoryStatus,
    MergeCheckDto, MergeEntryDto, MergeFailureDto, MergeStepDto, Message, MessageKind,
    MessagePageDto, MessageTargetDto, ModelChoice, ModelDefaults, ModelHintDto, ModelOption,
    ModelSettings, ModelStatsDto, ModelStatsRowDto, NodeBox, NodeDetail, NodeStatus, NodeView,
    NoticeDto, NoticeKindDto, NotifyEventDto, OnboardingEnvFileDto, OnboardingEnvSkipReasonDto,
    OnboardingFindingsDto, OnboardingIconDto, OnboardingIconFormatDto, OnboardingPlanFileDto,
    OnboardingRuleFileDto, OnboardingRunDto, OnboardingStackItemDto, OnboardingStackKindDto,
    OpenedPrDto, Overlap, PackItemView, PackSectionKind, PackSectionView, PackSourceView,
    PairedClientDto, PairingCodeDto, PauseReason, PendingWork, PermissionMode, PermissionOption,
    PermissionOptionKind, PermissionRequest, PermissionStatus, PhaseDetail, PhaseView, PlanCrumb,
    PlanDecision, PlanDeleted, PlanEdge, PlanEntry, PlanEntryStatus, PlanLayout, PlanNode,
    PlanNodeInput, PlanNodeKind, PlanOverview, PlanPath, PlanPhase, PlanPhaseInput,
    PreviewServerDto, ProfileSource, Progress, ProgressReport, Project, ProjectIcon,
    ProjectIconInput, ProjectRepo, ProjectSettingsDto, ProviderAvailability, ProviderBinary,
    ProviderCheck, ProviderInfo, ProviderSetupState, ProviderSetupStatus, QuestionAnswerDto,
    QuestionDto, QuestionOptionDto, QuestionStatusDto, QueueReason, QueuedRepoDto, Recipient,
    Reconciliation, RecordStatus, RecordVersion, RemoteAuditDto, RepoAccess, RepoCheckout,
    RepoCheckpoints, RepoFiles, RepoMerge, RepoOnboardingFindingsDto, RepoReview,
    RepoSettingsViewDto, RepoStatusDto, ReportDto, ReportOutcome, ResourceBudget, ResourceView,
    RestoreOutcome, ResumeStatus, ReviewFindingDto, ReviewStateDto, ReviewTarget, ReviewVerdictDto,
    ReviewerPolicyDto, RoleFilterDto, RoleModel, RoleModelSourceDto, RoleModelViewDto,
    RollbackOutcome, RuleBatch, RuleCheck, RuleCountsDto, RuleExportFile, RuleFileFormat,
    RuleImportCandidate, RuleImportPreview, RuleImportSource, RuleInput, RuleIssue, RuleIssueKind,
    RulePairIssue, RuleScope, RuleSource, RuleView, SaveAsDto, SearchKind, SearchMode, SecretDto,
    SecretNameViewDto, SecretScopeDto, SecretUseDto, SecretUseOutcomeDto, SemanticModelInfo,
    SemanticSearchStatus, Sender, ServerKindDto, ServerStateDto, SettingsAutonomyDto,
    SettingsSectionDto, SetupFix, SetupProblem, SignInProgress, SizeDurationsDto, SkillInputDto,
    SkillSourceDto, SkillViewDto, SleepReason, SourceRef, StaleReason, StaleRule, StatsWindowDto,
    StopReason, StorageClass, StorageDisk, StorageItem, StorageItemKind, StorageReport, SystemLoad,
    SystemLoadSnapshot, Task, TaskBrief, TaskCancellation, TaskCheckpoints, TaskContextKind,
    TaskContextView, TaskDecision, TaskEdit, TaskLink, TaskLinkKind, TaskReview,
    TaskReviewRecordDto, TaskSize, TaskSpec, TaskStatus, TaskTimeline, TimelineEntry, TimelineLane,
    TimelineRef, TokenBudgetDto, TokenUsage, ToolCallStatus, ToolCheck, ToolKind, UnsavedCheckout,
    UpdateOutcome, UpdatePhase, UpdateProgress, UpdateResult, UpdateSettings, UpdateStatus,
    UsageGroupDto, UsageMeterDto, UsageMeterKind, UsageMeterStatus, UsagePoolDto, UsagePoolState,
    UsageRowDto, UsageSource, UsageSummaryDto, UsageWindowDto, WaitMode,
};
pub use dto::{
    ArchiveOptions, ArchiveOrigin, ArchivePreview, EntityCount, ExportReport, ExportedProject,
    FormatUpgrade, ImportChoice, ImportMode, ImportReport, ProjectImportReport, ProjectOutcome,
    ProjectPreview, RepoChoice, RepoOutcome, RepoPreview, RepoReport, RepoSelection,
};
pub use dto::{
    BudgetInputDto, BudgetLevelDto, BudgetPeriodDto, BudgetScopeDto, BudgetStatusDto,
    DailyTokensDto,
};
pub use dto::{DownloadDto, DownloadSource, UploadDto};
pub use dto::{LiveCap, PromptDelivery, QueuedStart, QueuedStartKind, SessionPolicy, SessionSlots};
pub use dto::{
    MOVE_FORMAT_VERSION, MoveAgentRef, MoveBlocker, MoveBusy, MoveCheckout, MoveCheckoutKind,
    MoveDevice, MoveFileDto, MoveImportReport, MoveJobDto, MoveMode, MovePreflight,
    MoveProviderNeed, MoveProviderState, MoveRepoCheck, MoveRepoTarget, MoveStep, MoveTargetCheck,
    ProjectMovedDto, RemoteAccess, UnpushedBranch,
};
pub use dto::{
    TemplateApplyReportDto, TemplateAutonomyDto, TemplateChangeDto, TemplateChangeOpDto,
    TemplateCountsDto, TemplateDto, TemplateItemKindDto, TemplateOriginDto, TemplatePreviewDto,
    TemplateRoleDto, TemplateRuleDto, TemplateServerDto, TemplateSkillDto, TemplateSourceDto,
    TemplateSummaryDto,
};
pub use envelope::{ClientMessage, Outcome, ServerMessage};
pub use error::{ApiError, ErrorCode};
pub use event::Event;
pub use export::{ExportError, export_typescript};
pub use ids::{
    AgentId, AttachmentId, BudgetId, ChangesetId, CommandId, DownloadId, FeedEntryId, ForgeLinkId,
    MemoryRecordId, MergeEntryId, MessageId, MoveId, PermissionRequestId, PhaseId, PlanNodeId,
    ProjectId, QuestionGroupId, QuestionId, QueuedPromptId, RepoId, ReportId, RequestId, ReviewId,
    SecretId, TaskId, UnixMillis, UploadId,
};
pub use maintenance::{
    MaintenanceDaemon, MaintenanceHello, MaintenanceReply, MaintenanceRequest, MaintenanceStatus,
};
pub use output::CommandOutput;
pub use remote::{
    ConnectPath, ControlClientMessage, ControlEvent, ControlOutcome, ControlOutput, ControlRequest,
    ControlServerMessage, DEFAULT_REMOTE_PORT, DeviceRecord, DeviceStatus, DeviceStatusEntry,
    FORWARD_HEADER_LIMIT, ForwardHeader, ForwardRecord, ForwardState, ForwardStatus, Transport,
    UNNAMED_DAEMON_NAME,
};

/// Wire protocol version spoken by this crate.
pub const PROTOCOL_VERSION: u32 = 1;
