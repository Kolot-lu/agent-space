//! Successful command payloads on the wire.

use crate::dto::{
    self, Agent, AgentEvent, AttachmentDto, CommandRun, DoctorReport, FolderScan, Message,
    ModelChoice, ModelOption, ModelSettings, PermissionRequest, Project, ProviderInfo,
    ProviderSetupStatus, SystemLoadSnapshot, Task,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Successful result body inside a response `outcome`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)]
pub enum CommandOutput {
    /// Command completed with no payload.
    Done,
    /// List of projects.
    Projects {
        /// Projects.
        projects: Vec<Project>,
    },
    /// A single project.
    Project {
        /// Project.
        project: Project,
    },
    /// Folder scan for the new-project sheet.
    FolderScan {
        /// Scan result.
        scan: FolderScan,
    },
    /// Project icon image bytes (always PNG after processing).
    ProjectIcon {
        /// MIME type (`image/png`).
        mime: String,
        /// Base64-encoded PNG bytes.
        data_base64: String,
    },
    /// List of agents.
    Agents {
        /// Agents.
        agents: Vec<Agent>,
    },
    /// A single agent.
    Agent {
        /// Agent.
        agent: Agent,
    },
    /// What removing an agent did, or what stands in its way.
    AgentRemoval {
        /// Outcome of the removal.
        removal: dto::AgentRemoval,
    },
    /// Agent timeline events.
    AgentEvents {
        /// Events in ascending sequence order.
        events: Vec<AgentEvent>,
    },
    /// List of tasks.
    Tasks {
        /// Tasks.
        tasks: Vec<Task>,
    },
    /// Notification event switches of this daemon.
    NotifySettings {
        /// One entry per event kind, in settings-screen order.
        events: Vec<dto::NotifyEventDto>,
    },
    /// The template gallery: starters first, then imported ones.
    Templates {
        /// Gallery cards.
        templates: Vec<dto::TemplateSummaryDto>,
    },
    /// One template with its content.
    Template {
        /// The template.
        template: dto::TemplateDto,
    },
    /// A template that was just imported.
    TemplateImported {
        /// Its gallery card.
        template: dto::TemplateSummaryDto,
    },
    /// A project exported as a template.
    TemplateExported {
        /// Written file (absolute, on the daemon machine).
        path: String,
    },
    /// What applying a template would do.
    TemplatePreview {
        /// The preview lines.
        preview: dto::TemplatePreviewDto,
    },
    /// What applying a template did.
    TemplateApplied {
        /// The report.
        report: dto::TemplateApplyReportDto,
    },
    /// Overlapping active-task pairs.
    Overlaps {
        /// Pairs sorted with `task_a` before `task_b`.
        overlaps: Vec<dto::Overlap>,
    },
    /// Servers detected for an agent, ordered by port.
    PreviewServers {
        /// Detected servers, stopped ones included.
        servers: Vec<dto::PreviewServerDto>,
    },
    /// The Preview settings.
    PreviewSettings {
        /// Browser binary override for screenshots; absent when the lookup is used.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        browser_path: Option<String>,
    },
    /// Merge-queue entries for a project.
    MergeQueue {
        /// Entries oldest first.
        entries: Vec<dto::MergeEntryDto>,
    },
    /// One merge-queue entry after retry.
    MergeEntry {
        /// Entry after the mutation.
        entry: dto::MergeEntryDto,
    },
    /// Forge settings, mapping and links of a project.
    Forge {
        /// The Integrations view.
        view: dto::ForgeViewDto,
    },
    /// Token owner and scopes.
    ForgeAccount {
        /// Account the forge reported.
        account: dto::ForgeAccountDto,
    },
    /// One project repository after merge checks change.
    Repo {
        /// Repository snapshot including merge checks.
        repo: dto::ProjectRepo,
    },
    /// A single task.
    Task {
        /// Task.
        task: Task,
    },
    /// Task review snapshot.
    TaskReview {
        /// Review.
        review: dto::TaskReview,
    },
    /// Approve / merge outcome.
    ApproveOutcome {
        /// Outcome.
        outcome: dto::ApproveOutcome,
    },
    /// Task timeline assembled from stored data.
    TaskTimeline {
        /// Timeline.
        timeline: dto::TaskTimeline,
    },
    /// Task checkpoints snapshot.
    TaskCheckpoints {
        /// Checkpoints.
        checkpoints: dto::TaskCheckpoints,
    },
    /// A single checkpoint.
    Checkpoint {
        /// Checkpoint.
        checkpoint: dto::Checkpoint,
    },
    /// File change list (checkpoint diff or similar).
    FileChanges {
        /// Changed files.
        files: Vec<dto::FileChange>,
    },
    /// Rollback outcome.
    RollbackOutcome {
        /// Outcome.
        outcome: dto::RollbackOutcome,
    },
    /// List of mailbox messages.
    Messages {
        /// Messages.
        messages: Vec<Message>,
    },
    /// Pending permission requests.
    Permissions {
        /// Permission requests.
        requests: Vec<PermissionRequest>,
    },
    /// Doctor report.
    Doctor {
        /// Report.
        report: DoctorReport,
    },
    /// Git setup: install state and global identity.
    GitSetup {
        /// Current setup.
        setup: dto::GitSetupDto,
    },
    /// Registered providers.
    Providers {
        /// Providers sorted by id.
        providers: Vec<ProviderInfo>,
    },
    /// Model catalog for one provider.
    Models {
        /// Provider id that was queried.
        provider: String,
        /// Selectable models.
        models: Vec<ModelOption>,
        /// `"discovered"` or `"fallback"`.
        source: String,
        /// Discovery time (Unix millis) when `source` is `"discovered"`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        discovered_at: Option<crate::UnixMillis>,
    },
    /// Model settings snapshot.
    ModelSettings {
        /// Settings.
        settings: ModelSettings,
    },
    /// A resolved model choice.
    Model {
        /// Effective model.
        model: ModelChoice,
    },
    /// Setup status for every available provider.
    ProviderStatuses {
        /// Statuses in catalog order.
        statuses: Vec<ProviderSetupStatus>,
    },
    /// Setup status for one provider.
    ProviderStatus {
        /// Status. Never includes an API key.
        status: ProviderSetupStatus,
    },
    /// One command run.
    CommandRun {
        /// Command run snapshot.
        run: CommandRun,
    },
    /// List of command runs.
    Commands {
        /// Command runs.
        commands: Vec<CommandRun>,
    },
    /// Trailing output lines of a command run.
    CommandLines {
        /// Output lines (oldest of the tail first).
        lines: Vec<String>,
    },
    /// System load sample with queue pressure.
    SystemLoad {
        /// Load, heavy count, limits and queue length.
        snapshot: SystemLoadSnapshot,
    },
    /// Confirm-dialog snapshot before a panic.
    PanicPreview {
        /// Running (incl. starting) agent-owned commands.
        running_commands: u32,
        /// Queued agent-owned commands.
        queued_commands: u32,
        /// Agents that would be paused.
        agents: Vec<crate::AgentId>,
        /// Distinct projects touched, sorted.
        projects: Vec<crate::ProjectId>,
    },
    /// Work a shutdown would stop or lose.
    PendingWork {
        /// The counts.
        work: dto::PendingWork,
    },
    /// Result of a panic.
    PanicReport {
        /// Running commands killed.
        killed_commands: u32,
        /// Queued commands cancelled.
        cancelled_commands: u32,
        /// Agents successfully paused.
        paused_agents: Vec<crate::AgentId>,
        /// Distinct projects touched, sorted.
        projects: Vec<crate::ProjectId>,
        /// Short human failure texts.
        failures: Vec<String>,
    },
    /// Backup listing with data-dir metadata.
    BackupList {
        /// Listing payload.
        list: dto::BackupList,
    },
    /// A single backup entry.
    BackupInfo {
        /// Backup.
        backup: dto::BackupInfo,
    },
    /// Staged restore result.
    RestoreOutcome {
        /// Outcome.
        outcome: dto::RestoreOutcome,
    },
    /// Updated daily backup retention.
    BackupKeepDaily {
        /// Stored keep count.
        keep: u32,
    },
    /// Daemon update status.
    UpdateStatus {
        /// Status after the command.
        status: dto::UpdateStatus,
    },
    /// Stored update settings.
    UpdateSettings {
        /// Settings after the command.
        settings: dto::UpdateSettings,
    },
    /// Result of an export.
    ExportReport {
        /// Report.
        report: dto::ExportReport,
    },
    /// Dry-run preview of an archive.
    ArchivePreview {
        /// Preview.
        preview: dto::ArchivePreview,
    },
    /// Result of an import.
    ImportReport {
        /// Report.
        report: dto::ImportReport,
    },
    /// What the source found before a move.
    MovePreflight {
        /// Preflight.
        preflight: dto::MovePreflight,
    },
    /// A move as the source keeps it.
    MoveJob {
        /// Move.
        job: dto::MoveJobDto,
    },
    /// The open or last move of a project; `None` when it never moved.
    ProjectMove {
        /// Move, if any.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        job: Option<dto::MoveJobDto>,
    },
    /// What the target found before a move.
    MoveTargetCheck {
        /// Check.
        check: dto::MoveTargetCheck,
    },
    /// Result of importing a moved project on the target.
    MoveImportReport {
        /// Report.
        report: dto::MoveImportReport,
    },
    /// Active provider limit timers.
    Limits {
        /// Active limits.
        limits: Vec<dto::LimitState>,
    },
    /// Stored account-usage snapshots.
    AccountUsage {
        /// Snapshots sorted by provider id.
        usage: Vec<dto::AccountUsageDto>,
    },
    /// One stored chat attachment.
    Attachment {
        /// Attachment metadata.
        attachment: AttachmentDto,
    },
    /// Attachment metadata for message chips.
    Attachments {
        /// Attachments found for the requested ids, in request order.
        attachments: Vec<AttachmentDto>,
    },
    /// Image bytes for a chat attachment preview.
    AttachmentContent {
        /// MIME type of the stored attachment.
        mime: String,
        /// Base64-encoded file bytes.
        data_base64: String,
    },
    /// Where a chunked upload stands.
    Upload {
        /// Upload state.
        upload: dto::UploadDto,
    },
    /// A prepared download.
    Download {
        /// Download description.
        download: dto::DownloadDto,
    },
    /// One chunk of a download.
    DownloadChunk {
        /// Chunk bytes, base64.
        data: String,
        /// Whether this chunk reaches the end of the content.
        eof: bool,
    },
    /// Project memory size and embedder health.
    MemoryStatus {
        /// Status snapshot.
        status: dto::MemoryStatus,
    },
    /// Memory search or browse results.
    MemorySearch {
        /// Hits, mode and kind counts.
        results: dto::MemorySearchView,
    },
    /// One authored memory record with history.
    MemoryRecord {
        /// Inspector view.
        record: dto::MemoryRecordView,
    },
    /// Semantic-search switch after a change.
    SemanticSearch {
        /// New switch and embedder state.
        status: dto::SemanticSearchStatus,
    },
    /// Device resource snapshot.
    Resources {
        /// Facts, budget, limits and background gate.
        view: dto::ResourceView,
    },
    /// Agent session policy of this device.
    SessionPolicy {
        /// Stored policy.
        policy: dto::SessionPolicy,
        /// The live-session cap Auto resolves to on this device.
        auto_cap: u32,
    },
    /// Live agent sessions, the cap and the start queue.
    SessionSlots {
        /// Slots snapshot.
        slots: dto::SessionSlots,
    },
    /// What happened to a prompt.
    PromptDelivery {
        /// Sent now, steered into the running turn, or queued.
        delivery: dto::PromptDelivery,
    },
    /// An agent's queued prompts, oldest first.
    QueuedPrompts {
        /// Waiting prompts.
        prompts: Vec<dto::QueuedPromptDto>,
    },
    /// One queued prompt after an edit.
    QueuedPrompt {
        /// The edited prompt.
        prompt: dto::QueuedPromptDto,
    },
    /// Cached project storage report.
    Storage {
        /// Accounting snapshot.
        report: dto::StorageReport,
    },
    /// Result of a storage cleanup pass.
    Cleanup {
        /// Removed, kept and needs-approval items plus freed bytes.
        outcome: dto::CleanupOutcome,
    },
    /// Depth-limited plan tree with progress and forecast.
    PlanOverview {
        /// Overview payload.
        overview: dto::PlanOverview,
    },
    /// One plan node with breadcrumb, children and tasks.
    PlanNodeDetail {
        /// Node detail.
        detail: dto::NodeDetail,
    },
    /// One phase with its tasks.
    PlanPhaseDetail {
        /// Phase detail.
        detail: dto::PhaseDetail,
    },
    /// Product and per-phase progress.
    PlanProgress {
        /// Progress report.
        report: dto::ProgressReport,
    },
    /// Canvas boxes for visible plan nodes.
    PlanLayout {
        /// Layout payload.
        layout: dto::PlanLayout,
    },
    /// A stored plan node.
    PlanNode {
        /// Node.
        node: dto::PlanNode,
    },
    /// Count of nodes removed by a delete.
    PlanDeleted {
        /// Deleted node count.
        deleted: dto::PlanDeleted,
    },
    /// A stored phase.
    PlanPhase {
        /// Phase.
        phase: dto::PlanPhase,
    },
    /// Project rules matching a list filter.
    Rules {
        /// Rules in store order after the filter.
        rules: Vec<dto::RuleView>,
    },
    /// One rule, with supersede history on `GetRule` and empty history after a write.
    Rule {
        /// Rule view.
        rule: dto::RuleView,
        /// This rule and its predecessors, newest first. Empty after a write.
        history: Vec<dto::RecordVersion>,
    },
    /// The newest coordinator review batch, if any is left to undo.
    LastRuleBatch {
        /// Batch summary.
        batch: Option<dto::RuleBatch>,
    },
    /// Result of undoing a coordinator review batch.
    RuleBatchUndone {
        /// Rules put back to Proposed.
        restored: u32,
        /// Rules changed again since the batch, left alone.
        skipped: u32,
    },
    /// Active rules that look unused, unconfirmed, or point at gone files or modules.
    StaleRules {
        /// Stale rules, oldest first.
        rules: Vec<dto::StaleRule>,
    },
    /// Duplicate and conflict pairs among Active rules.
    RuleConflicts {
        /// Pairs, Conflict first, then similarity descending.
        pairs: Vec<dto::RulePairIssue>,
    },
    /// Duplicate and conflict hits for a draft rule.
    RuleIssues {
        /// Hits, Conflict first, then similarity descending.
        issues: Vec<dto::RuleIssue>,
    },
    /// Tracked rule files the user can import.
    RuleImportSources {
        /// Sources sorted by path.
        sources: Vec<dto::RuleImportSource>,
    },
    /// Split candidates from one import source.
    RuleImportPreview {
        /// Preview of the requested file.
        preview: dto::RuleImportPreview,
    },
    /// Rendered export files. Nothing is written to the repo.
    RuleExport {
        /// Files in group order.
        files: Vec<dto::RuleExportFile>,
    },
    /// Context pack for a task: the assignment snapshot, a live rebuild, or none.
    TaskContext {
        /// Snapshot or live pack. `None` when `live` is false and no snapshot exists.
        context: Option<dto::TaskContextView>,
    },
    /// Project feed entries, newest first.
    Feed {
        /// Feed lines.
        entries: Vec<dto::FeedEntryDto>,
    },
    /// Stored work reports.
    Reports {
        /// Reports in the requested order.
        reports: Vec<dto::ReportDto>,
    },
    /// Autonomy policy, state and budget use.
    Autonomy {
        /// Stored or default policy.
        policy: dto::AutonomyPolicy,
        /// Running or stopped state.
        state: dto::AutonomyState,
        /// Tokens counted toward the current or last run.
        tokens_used: u64,
        /// Whole minutes since the run started.
        minutes_used: u32,
    },
    /// Secret metadata. Values are never included.
    Secrets {
        /// Secrets in name then env order.
        secrets: Vec<dto::SecretDto>,
    },
    /// One secret after create or update. The value is never included.
    Secret {
        /// Secret metadata.
        secret: dto::SecretDto,
    },
    /// Newest secret injections of a project. Values are never included.
    SecretUses {
        /// Audit rows, newest first.
        uses: Vec<dto::SecretUseDto>,
    },
    /// One secret value after reveal. The value is redacted in `Debug`.
    SecretValue {
        /// Vault value. Travels UI ← daemon only after user presence.
        value: crate::SensitiveString,
    },
    /// Secret after rotate, plus unfinished runs that resolved it.
    SecretRotated {
        /// Updated metadata. The value is never included.
        secret: dto::SecretDto,
        /// Unfinished command ids that resolved this secret.
        affected_runs: Vec<crate::ids::CommandId>,
    },
    /// Per-repo git status without a network fetch.
    RepoStatuses {
        /// Status rows in project repo order.
        statuses: Vec<dto::RepoStatusDto>,
    },
    /// Repository paths matching a file search.
    RepoFiles {
        /// Repo-relative paths, best match first.
        paths: Vec<String>,
    },
    /// Command runs after restart.
    RestartedCommands {
        /// Restarted runs.
        commands: Vec<crate::dto::CommandRun>,
    },
    /// Questions of a project, newest first.
    Questions {
        /// Questions in list order.
        questions: Vec<dto::QuestionDto>,
    },
    /// One question after get, answer, escalate or cancel.
    Question {
        /// Question payload.
        question: dto::QuestionDto,
    },
    /// Changesets of a project, newest first.
    Changesets {
        /// Changesets in list order.
        changesets: Vec<dto::ChangesetDto>,
    },
    /// One changeset after get, propose, approve, reject, retry or undo.
    Changeset {
        /// Changeset payload.
        changeset: dto::ChangesetDto,
    },
    /// Onboarding result: the changeset id and stored findings.
    Onboarding {
        /// Findings stored for the onboarding changeset.
        findings: dto::OnboardingFindingsDto,
    },
    /// Stored onboarding findings for one changeset.
    OnboardingFindings {
        /// Findings payload.
        findings: dto::OnboardingFindingsDto,
    },
    /// When onboarding last ran; `last` is absent when it never ran.
    OnboardingStatus {
        /// Latest run.
        last: Option<dto::OnboardingRunDto>,
    },
    /// Project settings snapshot. Secret values are never included.
    ProjectSettings {
        /// Settings read model.
        settings: dto::ProjectSettingsDto,
    },
    /// MCP servers of a project. Values are never included.
    McpServers {
        /// Servers in list order, repo files included.
        servers: Vec<dto::McpServerViewDto>,
    },
    /// One MCP server after add, update or enable. Values are never included.
    McpServer {
        /// Server view.
        server: dto::McpServerViewDto,
    },
    /// Built-in MCP catalog.
    McpCatalog {
        /// Catalog entries in catalog order.
        entries: Vec<dto::McpCatalogEntryDto>,
    },
    /// Parse preview of pasted MCP JSON. Values are never included.
    McpJsonParsed {
        /// Parsed servers and vault key names.
        parsed: dto::McpJsonParseDto,
    },
    /// Outcome of adding servers from pasted JSON.
    McpJsonAdded {
        /// Env or header names whose values moved into the vault.
        moved: Vec<String>,
    },
    /// Skills of a project, including the global library.
    Skills {
        /// Skills in list order.
        skills: Vec<dto::SkillViewDto>,
    },
    /// One skill after add, refresh or a role change.
    Skill {
        /// Skill view.
        skill: dto::SkillViewDto,
    },
    /// Token usage summary for a window and grouping.
    UsageSummary {
        /// Totals, grouped rows and the last seven daily buckets.
        summary: dto::UsageSummaryDto,
    },
    /// Standing budget statuses.
    Budgets {
        /// Status of each visible budget.
        statuses: Vec<dto::BudgetStatusDto>,
    },
    /// One standing budget after save.
    Budget {
        /// Saved budget.
        budget: dto::TokenBudgetDto,
    },
    /// Model stats for finished tasks.
    ModelStats {
        /// Rows, hints and unattributed count.
        stats: dto::ModelStatsDto,
    },
    /// Reviewer policy for a project.
    ReviewerPolicy {
        /// Stored reviewer settings.
        policy: dto::ReviewerPolicyDto,
    },
    /// Stored reviewer records for a task.
    TaskReviews {
        /// Reviews oldest first.
        reviews: Vec<dto::TaskReviewRecordDto>,
    },
    /// Paired remote devices.
    PairedClients {
        /// Devices, oldest pairing first.
        clients: Vec<dto::PairedClientDto>,
    },
    /// A new pairing code.
    PairingCode {
        /// Code and daemon identity.
        code: dto::PairingCodeDto,
    },
    /// Audited remote commands.
    RemoteAudit {
        /// Rows, newest first.
        entries: Vec<dto::RemoteAuditDto>,
    },
    /// Sub-folders of one folder on the daemon's machine.
    DirListing {
        /// Listed folder (absolute, on the daemon's machine).
        path: String,
        /// Parent folder when it is still inside the allowed roots.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        parent: Option<String>,
        /// Sub-folders sorted by name; files are never listed.
        entries: Vec<dto::DirEntryDto>,
    },
    /// A repository cloned on the daemon's machine.
    ClonedRepo {
        /// Absolute path of the new clone.
        path: String,
    },
}
