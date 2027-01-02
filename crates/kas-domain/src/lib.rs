//! Pure domain model of Kolot Agent Space: identifiers, entities, state machines and domain events.
//!
//! Owns the pure model: typed identifiers, entities, status enums with transitions, and domain
//! events. Depends on no other workspace crate and performs no I/O or async work. Status changes
//! go through domain transitions only; adapters and use cases consume these types, they do not
//! redefine them.

mod account_usage;
mod agent;
mod attachment;
/// Autonomy policy, budget and stop-reason types.
pub mod autonomy;
mod changeset;
pub mod command;
mod error;
mod event;
mod event_map;
mod event_merge;
mod forge;
mod ids;
mod memory;
mod merge;
mod message;
mod message_target;
mod model;
mod model_defaults;
mod names;
mod onboarding;
mod overlap;
mod paths;
mod permission;
mod plan;
mod preview;
mod project;
mod question;
mod queued_prompt;
mod remote;
mod repo;
mod repo_path;
mod report;
mod review;
mod review_finding;
mod rule;
mod secret;
mod stats;
mod storage;
mod task;
/// Token-count estimate used by context-pack budgeting.
pub mod tokens;
mod tooling;
mod usage;

/// Test-only path helpers shared across workspace crates.
#[doc(hidden)]
pub mod test_support;

pub use account_usage::{
    AccountUsage, UsageMeter, UsageMeterKind, UsageMeterStatus, UsagePool, UsagePoolState,
    UsageSource,
};
pub use agent::{
    Agent, AgentCommand, AgentKind, AgentStatus, AgentWorkspace, PermissionMode, RepoCheckout,
    SleepReason,
};
pub use attachment::{Attachment, AttachmentKind};
pub use autonomy::{
    AutonomyMode, AutonomyPolicy, AutonomyState, Budget, ReviewerPolicy,
    StopReason as AutonomyStopReason, format_token_count,
};
pub use changeset::{
    ChangeAuthor, ChangeClass, ChangeItem, ChangeKind, Changeset, ItemStatus, UndoData,
    is_repo_relative_target,
};
pub use command::{
    CommandClass, CommandDigest, CommandOrigin, CommandProgress, CommandRun, CommandStatus,
    CommandStep, DIGEST_BUDGET, ERROR_PATTERNS, Killer, QueueReason, WaitMode, build_digest,
    classify_command, killer_label, line_matches_error, render_digest, truncate_bytes,
};
pub use error::DomainError;
pub use event::{
    AgentEvent, AgentEventKind, LimitKind, PlanEntry, PlanEntryStatus, StopReason, ToolCallStatus,
    ToolKind,
};
pub use event_merge::{is_chunk, join_chunk, merge_text_chunks, same_chunk_kind};
pub use forge::{
    CiState, FORGE_POLL_MAX_SECS, FORGE_POLL_SECS, ForgeConnection, ForgeKind, ForgeLink,
    ForgeLinkKind, ForgeOption, ForgeOptions, ForgeRepoMap, ForgeSettings, ForgeSlug,
    MAX_FIX_TASKS_PER_PR, NewForgeLink, PrState, RestoreForgeLink,
};
pub use ids::{
    AgentId, AttachmentId, BudgetId, ChangesetId, CommandId, DownloadId, FeedEntryId, ForgeLinkId,
    McpServerId, MemoryRecordId, MergeEntryId, MessageId, MoveId, PendingSecretId,
    PermissionRequestId, PhaseId, PlanNodeId, ProjectId, QuestionGroupId, QuestionId,
    QueuedPromptId, RepoId, ReportId, ReviewId, SecretId, SecretUseId, SkillId, TaskId, UploadId,
};
pub use memory::{
    BlobHash, Chunk, ChunkSource, CodeMapSlice, ContextPack, FileIndex, Language, MemoryKind,
    MemoryQuery, MemoryRecord, ModuleSummary, NewRecord, PackItem, PackSection, PackSectionKind,
    PackSource, PlanRef, RecordLink, RecordStatus, SearchHit, SearchKind, SearchMode,
    SearchResults, SummaryView, Symbol, SymbolKind, fit_pack, plan_text_hash,
};
pub use merge::{
    MAX_ADVANCE_ATTEMPTS, MAX_MERGE_CHECKS, MergeCheck, MergeEntry, MergeFailure, MergeStep,
    NewMergeEntry, RestoreMergeEntry,
};
pub use message::{Message, MessageKind, Recipient, Sender};
pub use message_target::{MessagePage, MessageTarget};
pub use model::ModelChoice;
pub use model_defaults::ModelDefaults;
pub use names::{
    AgentName, ModelId, ProjectName, ProviderId, ReasoningEffort, RepoName, RoleName, SessionId,
    TaskTitle,
};
pub use onboarding::{
    CommandFound, CommandKind, EnvFileFound, EnvSkipReason, GitInfo, IconFormat, IconFound,
    McpConfigFound, PlanFileFound, RepoFindings, RuleFileFound, SkillFound, StackItem, StackKind,
};
pub use overlap::{overlapping_paths, overlapping_repo_paths};
pub use paths::plain_path;
pub use permission::{
    Answerer, PermissionOption, PermissionOptionKind, PermissionRequest, PermissionStatus,
};
pub use plan::{
    Confidence, DurationSample, EdgeKind, Evidence, Forecast, ImportNode, ImportPhase,
    ImportStatus, ImportTask, LayoutOptions, MAX_IMPORT_FILE_BYTES, MAX_IMPORT_NODES,
    MAX_IMPORT_TASKS, NodeBox, NodeInput, NodeStatus, Outline, OutlineEntry, OutlineError,
    OutlinePhase, ParseHints, ParsedPlan, Phase, PhaseInput, PlanEdge, PlanNode, PlanNodeKind,
    PlanPath, PlanPathError, Progress, Reconciliation, RemainingTask, SourceRef, TaskFacts,
    check_parent, check_plan_file_path, forecast, layout_tree, outline_to_plan, parse_plan,
    parse_plan_with, reconcile_import_task, reconcile_item, reconcile_spec, rollup_all,
    rollup_nodes, rollup_phase, task_progress, task_spec_text, worst_verdict,
};
pub use preview::{BindScope, ServerKind, label as label_server};
pub use project::{
    IconColor, IsolationMode, MoveMode, PROJECT_DESCRIPTION_MAX_CHARS, Project, ProjectDescription,
    ProjectIcon, ProjectIdentity, ProjectMoved, ProjectPatch,
};
pub use question::{
    AnswerSource, NewQuestion, QUESTION_MAX_OPTIONS, Question, QuestionAnswer, QuestionAsk,
    QuestionOption, QuestionStatus, check_options, question_fingerprint,
};
pub use queued_prompt::QueuedPrompt;
pub use remote::{
    AuditOutcome, ClientKey, DevicePermission, PairedClient, PairingCode, RemoteAuditEntry,
    RestorePairedClient, client_message, ct_eq, server_message,
};
pub use repo::{Repo, RepoAccess};
pub use repo_path::{RepoPath, format_repo_path, parse_repo_path, repo_prefix};
pub use report::{FeedEntry, FeedKind, NewReport, Report, ReportOutcome};
pub use review::{ReviewState, ReviewVerdict, TaskReviewRecord};
pub use review_finding::{FindingSeverity, ReviewFinding, suggest_reviewer};
pub use rule::{
    CHECK_ISSUE_CAP, CONFLICT_MIN_SIMILARITY, CORRECTION_SIMILARITY, CheckKind,
    DUPLICATE_MIN_SIMILARITY, DaemonCheck, ExportFile, ImportCandidate, RuleCheck, RuleFileFormat,
    RuleGlob, RuleInput, RuleIssue, RuleIssueKind, RuleMeta, RuleScope, RuleSource, RuleTarget,
    STALE_WEEKS, StaleReason, StaleRule, classify_pair, glob_parts, has_negation, make_title,
    render_rules, rule_applies, rule_applies_in, rule_dedupe_key, rule_glob_matches,
    rule_import_source, rule_similarity, rule_text_key, rule_title_key, rule_tokens,
    scopes_overlap, split_rule_file, split_rules, without_import_source,
};
pub use secret::{
    DotenvParse, EnvReadPolicy, Redactor, Secret, SecretEnv, SecretImportItem, SecretKey,
    SecretName, SecretScope, SecretUse, SecretUseOutcome, SecretValue, env_label_for_file,
    is_env_file_name, is_env_file_name_any_case, is_example_env_file, is_protected_env_name,
    normalize_secret_description, parse_dotenv, slash_path,
};
pub use stats::{
    HINT_FIRST_PASS_GAP, HINT_MIN_TASKS, HINT_TOKEN_RATIO, ModelHint, ModelStats, ModelStatsRow,
    SizeDurations, StatsWindow, TaskSample, aggregate, size_bucket,
};
pub use storage::{
    ARTIFACT_FREE_AFTER, AUTO_REMOVE_AFTER, Actor, CACHE_DIR_NAMES, ClassHint, CleanupOutcome,
    CleanupRequest, KeepReason, StorageClass, StorageItem, StorageItemId, StorageItemKind,
    StorageMark, StorageReport, build_total_target, classify_artifact, classify_cache,
    classify_other, classify_temp, classify_worktree, default_build_budget, free_target,
    is_cache_dir_name, is_dependency_dir_name, low_free_line,
};
pub use task::{
    Cancellation, Estimate, HandIn, ResumeStatus, Task, TaskCommand, TaskDecision, TaskEdit,
    TaskLink, TaskLinkKind, TaskSize, TaskSpec, TaskStatus, ambiguous_tasks, change_link,
    current_task,
};
pub use tooling::{
    EnvBinding, EnvValue, McpServerConfig, McpServerInput, McpServerName, McpTransport, RoleFilter,
    Skill, SkillInput, SkillName, SkillSource, ToolSource,
};
pub use usage::{
    BudgetLevel, BudgetPeriod, BudgetScope, BudgetStatus, ContextUsage, DailyTokens, TokenBudget,
    TokenUsage, UsageEntry, UsageGroup, UsageRow, UsageWindow, token_percent,
};
