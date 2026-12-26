//! Application service handles shared by MCP tools.

use kas_app::QuestionService;
use kas_app::ports::CompletionGate;
use kas_app::services::{ContextService, MemoryService, RuleGate, RulesService};
use kas_app::{
    AgentService, AttachmentService, AutonomyService, ChangesetService, CheckpointService,
    CommandService, Deps, ForgeService, LimitService, MailboxService, MergeQueueService,
    ModelCatalogService, OnboardingService, OverlapService, PlanService, PreviewService,
    ProjectService, ReportService, ResourceGovernor, ReviewService, ReviewerService,
    SecretsService, SettingsService, StatsService, StorageService, TaskService, TemplateService,
    ToolingService, UsageService,
};
use std::sync::Arc;
use time::UtcOffset;

/// Services MCP tools call into. Construct once at the composition root.
pub struct McpApp {
    review: Arc<ReviewService>,
    merge_queue: Arc<MergeQueueService>,
    checkpoints: Arc<CheckpointService>,
    limits: Arc<LimitService>,
    local_offset: UtcOffset,
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    commands: Arc<CommandService>,
    governor: Arc<ResourceGovernor>,
    storage: Arc<StorageService>,
    overlap: Arc<OverlapService>,
    settings: Arc<SettingsService>,
    model_catalog: Arc<ModelCatalogService>,
    memory: Arc<MemoryService>,
    context: Arc<ContextService>,
    projects: ProjectService,
    tasks: TaskService,
    attachments: AttachmentService,
    plan: Option<Arc<PlanService>>,
    rules: Option<Arc<RulesService>>,
    reports: Option<Arc<ReportService>>,
    autonomy: Option<Arc<AutonomyService>>,
    secrets: Option<Arc<SecretsService>>,
    changesets: Option<Arc<ChangesetService>>,
    tooling: Option<Arc<ToolingService>>,
    plan_import: Option<Arc<kas_app::PlanImportService>>,
    usage: Option<Arc<UsageService>>,
    stats: Option<Arc<StatsService>>,
    onboarding: Option<Arc<OnboardingService>>,
    questions: Option<Arc<QuestionService>>,
    reviewer: Option<Arc<ReviewerService>>,
    forge: Option<Arc<ForgeService>>,
    templates: Option<Arc<TemplateService>>,
    preview: Option<Arc<PreviewService>>,
    sessions: Option<Arc<kas_app::SessionService>>,
}

impl Clone for McpApp {
    fn clone(&self) -> Self {
        Self {
            review: Arc::clone(&self.review),
            merge_queue: Arc::clone(&self.merge_queue),
            checkpoints: Arc::clone(&self.checkpoints),
            limits: Arc::clone(&self.limits),
            local_offset: self.local_offset,
            deps: self.deps.clone(),
            agents: Arc::clone(&self.agents),
            mailbox: Arc::clone(&self.mailbox),
            commands: Arc::clone(&self.commands),
            governor: Arc::clone(&self.governor),
            storage: Arc::clone(&self.storage),
            overlap: Arc::clone(&self.overlap),
            settings: Arc::clone(&self.settings),
            model_catalog: Arc::clone(&self.model_catalog),
            memory: Arc::clone(&self.memory),
            context: Arc::clone(&self.context),
            projects: ProjectService::new(self.deps.clone()),
            tasks: self.tasks.clone(),
            attachments: AttachmentService::new(self.deps.clone()),
            plan: self.plan.clone(),
            rules: self.rules.clone(),
            reports: self.reports.clone(),
            autonomy: self.autonomy.clone(),
            secrets: self.secrets.clone(),
            changesets: self.changesets.clone(),
            tooling: self.tooling.clone(),
            plan_import: self.plan_import.clone(),
            usage: self.usage.clone(),
            stats: self.stats.clone(),
            onboarding: self.onboarding.clone(),
            templates: self.templates.clone(),
            preview: self.preview.clone(),
            sessions: self.sessions.clone(),
            questions: self.questions.clone(),
            reviewer: self.reviewer.clone(),
            forge: self.forge.clone(),
        }
    }
}

impl McpApp {
    /// Builds handles over shared deps and the process-wide services.
    ///
    /// `agents`, `mailbox`, `commands`, `settings`, `model_catalog`, `review`, `checkpoints`,
    /// `limits`, `memory` and `context` should be the same instances used by the UI server so
    /// live sessions, the command queue, delivery, model defaults, catalogs, review/merge,
    /// checkpoints, limit timers and project memory stay consistent. `local_offset` is the
    /// daemon host offset used when formatting limit times.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        commands: Arc<CommandService>,
        governor: Arc<ResourceGovernor>,
        storage: Arc<StorageService>,
        overlap: Arc<OverlapService>,
        settings: Arc<SettingsService>,
        model_catalog: Arc<ModelCatalogService>,
        review: Arc<ReviewService>,
        merge_queue: Arc<MergeQueueService>,
        checkpoints: Arc<CheckpointService>,
        limits: Arc<LimitService>,
        memory: Arc<MemoryService>,
        context: Arc<ContextService>,
        local_offset: UtcOffset,
    ) -> Self {
        let app = Self {
            review,
            merge_queue,
            checkpoints,
            limits,
            local_offset,
            projects: ProjectService::new(deps.clone()),
            tasks: TaskService::new(deps.clone()),
            attachments: AttachmentService::new(deps.clone()),
            agents,
            mailbox,
            commands,
            governor,
            storage,
            overlap,
            settings,
            model_catalog,
            memory,
            context,
            deps,
            plan: None,
            rules: None,
            reports: None,
            autonomy: None,
            secrets: None,
            changesets: None,
            tooling: None,
            plan_import: None,
            usage: None,
            stats: None,
            onboarding: None,
            templates: None,
            preview: None,
            sessions: None,
            questions: None,
            reviewer: None,
            forge: None,
        };
        app.tasks.bind_agents(Arc::clone(&app.agents));
        app
    }

    /// Attaches the process-wide plan service used by plan MCP tools.
    #[must_use]
    pub fn with_plan(mut self, plan: Arc<PlanService>) -> Self {
        self.plan = Some(plan);
        self
    }

    /// Attaches the process-wide rules service used by rule MCP tools.
    ///
    /// Also gates [`TaskService::complete`] with [`RuleGate`] over these rules and the
    /// process-wide command queue.
    #[must_use]
    pub fn with_rules(mut self, rules: Arc<RulesService>) -> Self {
        let gate: Arc<dyn CompletionGate> = Arc::new(RuleGate::new(
            Arc::clone(&rules),
            self.deps.clone(),
            Arc::clone(&self.commands),
        ));
        self.tasks = TaskService::new(self.deps.clone()).with_gate(gate);
        self.tasks.bind_agents(Arc::clone(&self.agents));
        self.rules = Some(rules);
        self
    }

    /// Attaches the report service. Call after [`Self::with_rules`] so completion stays gated.
    #[must_use]
    pub fn with_reports(mut self, reports: Arc<ReportService>) -> Self {
        self.reports = Some(reports);
        self
    }

    /// Attaches autonomy stop conditions and `get_autonomy`.
    #[must_use]
    pub fn with_autonomy(mut self, autonomy: Arc<AutonomyService>) -> Self {
        self.autonomy = Some(autonomy);
        self
    }

    /// Attaches secret metadata listing (`list_secrets`).
    #[must_use]
    pub fn with_secrets(mut self, secrets: Arc<SecretsService>) -> Self {
        self.secrets = Some(secrets);
        self
    }

    /// Attaches the process-wide changeset service used by settings MCP tools.
    #[must_use]
    pub fn with_changesets(mut self, changesets: Arc<ChangesetService>) -> Self {
        self.changesets = Some(changesets);
        self
    }

    /// Attaches project MCP servers (`list_mcp_servers`, `request_mcp_server`).
    #[must_use]
    pub fn with_tooling(mut self, tooling: Arc<ToolingService>) -> Self {
        self.tooling = Some(tooling);
        self
    }

    /// Attaches the plan import service (`import_plan`, `reconcile_plan`).
    #[must_use]
    pub fn with_plan_import(mut self, service: Arc<kas_app::PlanImportService>) -> Self {
        self.plan_import = Some(service);
        self
    }

    /// Attaches the token usage ledger (`get_usage`).
    #[must_use]
    pub fn with_usage(mut self, usage: Arc<UsageService>) -> Self {
        self.usage = Some(usage);
        self
    }

    /// Attaches the model stats read model (`get_model_stats`).
    #[must_use]
    pub fn with_stats(mut self, stats: Arc<StatsService>) -> Self {
        self.stats = Some(stats);
        self
    }

    /// Attaches the server detection service (`list_preview_servers`).
    #[must_use]
    pub fn with_preview(mut self, preview: Arc<PreviewService>) -> Self {
        self.preview = Some(preview);
        self
    }

    /// Attaches the agent session service (the sessions line of `get_system_load`).
    #[must_use]
    pub fn with_sessions(mut self, sessions: Arc<kas_app::SessionService>) -> Self {
        self.sessions = Some(sessions);
        self
    }

    /// Attaches the project template service (`list_templates`, `preview_template`,
    /// `apply_template`).
    #[must_use]
    pub fn with_templates(mut self, templates: Arc<TemplateService>) -> Self {
        self.templates = Some(templates);
        self
    }

    /// Attaches the process-wide onboarding service used by onboarding MCP tools.
    #[must_use]
    pub fn with_onboarding(mut self, onboarding: Arc<OnboardingService>) -> Self {
        self.onboarding = Some(onboarding);
        self
    }

    /// Attaches coordinator questions (`ask_coordinator`, list/answer/escalate).
    #[must_use]
    pub fn with_questions(mut self, questions: Arc<QuestionService>) -> Self {
        self.questions = Some(questions);
        self
    }

    /// Attaches the forge service used by `get_forge_status`, `sync_forge_now` and task links.
    #[must_use]
    pub fn with_forge(mut self, forge: Arc<ForgeService>) -> Self {
        self.forge = Some(forge);
        self
    }

    /// Attaches the optional reviewer agent (`submit_review`, `get_review`).
    #[must_use]
    pub fn with_reviewer(mut self, reviewer: Arc<ReviewerService>) -> Self {
        self.tasks.bind_reviewer(Arc::clone(&reviewer));
        self.review.bind_reviewer(Arc::clone(&reviewer));
        self.reviewer = Some(reviewer);
        self
    }

    /// Agent lifecycle service.
    #[must_use]
    pub fn agents(&self) -> &AgentService {
        &self.agents
    }

    /// Mailbox send/inbox service.
    #[must_use]
    pub fn mailbox(&self) -> &MailboxService {
        &self.mailbox
    }

    /// Per-device command queue service.
    #[must_use]
    pub fn commands(&self) -> &CommandService {
        &self.commands
    }

    /// Device profile, budget and background gate.
    #[must_use]
    pub fn governor(&self) -> &ResourceGovernor {
        &self.governor
    }

    /// Project storage zone, cached reports and cleanup.
    #[must_use]
    pub fn storage(&self) -> &StorageService {
        &self.storage
    }

    /// Overlap detection across active tasks.
    #[must_use]
    pub fn overlap(&self) -> &OverlapService {
        &self.overlap
    }

    /// In-memory model defaults and last-used choices.
    #[must_use]
    pub fn settings(&self) -> &SettingsService {
        &self.settings
    }

    /// Provider model catalog (same instance as the UI server).
    #[must_use]
    pub fn model_catalog(&self) -> &ModelCatalogService {
        &self.model_catalog
    }

    /// Task review / approve-merge / send-back (same instance as the UI server).
    #[must_use]
    pub fn review(&self) -> &ReviewService {
        &self.review
    }

    /// Per-repo merge queue (same instance as the UI server).
    #[must_use]
    pub fn merge_queue(&self) -> &MergeQueueService {
        &self.merge_queue
    }

    /// Task worktree checkpoints / rollback (same instance as the UI server).
    #[must_use]
    pub fn checkpoints(&self) -> &CheckpointService {
        &self.checkpoints
    }

    /// Provider limit timers / resume-now (same instance as the UI server).
    #[must_use]
    pub fn limits(&self) -> &LimitService {
        &self.limits
    }

    /// Daemon host local offset for formatting limit reset times.
    #[must_use]
    pub fn local_offset(&self) -> UtcOffset {
        self.local_offset
    }

    /// Project service.
    #[must_use]
    pub fn projects(&self) -> &ProjectService {
        &self.projects
    }

    /// Task service.
    #[must_use]
    pub fn tasks(&self) -> &TaskService {
        &self.tasks
    }

    /// Chat attachment store and lookup.
    #[must_use]
    pub fn attachments(&self) -> &AttachmentService {
        &self.attachments
    }

    /// Project memory (index, search, records).
    #[must_use]
    pub fn memory(&self) -> &MemoryService {
        &self.memory
    }

    /// Task context packs.
    #[must_use]
    pub fn context(&self) -> &ContextService {
        &self.context
    }

    /// Built-in plan service, when the daemon wired it.
    #[must_use]
    pub fn plan(&self) -> Option<&PlanService> {
        self.plan.as_deref()
    }

    /// Project rules service, when the daemon wired it.
    #[must_use]
    pub fn rules(&self) -> Option<&RulesService> {
        self.rules.as_deref()
    }

    /// Work reports and the project feed, when wired.
    #[must_use]
    pub fn reports(&self) -> Option<&ReportService> {
        self.reports.as_deref()
    }

    /// Autonomy policy and stop conditions, when wired.
    #[must_use]
    pub fn autonomy(&self) -> Option<&AutonomyService> {
        self.autonomy.as_deref()
    }

    /// Secret metadata, when wired. Values stay in the vault.
    #[must_use]
    pub fn secrets(&self) -> Option<&SecretsService> {
        self.secrets.as_deref()
    }

    /// Settings changesets, when wired.
    #[must_use]
    pub fn changesets(&self) -> Option<&ChangesetService> {
        self.changesets.as_deref()
    }

    /// Project MCP servers, when wired.
    #[must_use]
    pub fn tooling(&self) -> Option<&ToolingService> {
        self.tooling.as_deref()
    }

    /// Plan import service, when wired.
    #[must_use]
    pub fn plan_import(&self) -> Option<&kas_app::PlanImportService> {
        self.plan_import.as_deref()
    }

    /// Token usage ledger, when wired.
    #[must_use]
    pub fn usage(&self) -> Option<&UsageService> {
        self.usage.as_deref()
    }

    /// Model stats read model, when wired.
    #[must_use]
    pub fn stats(&self) -> Option<&StatsService> {
        self.stats.as_deref()
    }

    /// Servers agents' processes listen on, when wired.
    #[must_use]
    pub fn preview(&self) -> Option<&PreviewService> {
        self.preview.as_deref()
    }

    /// Agent session policy and slots, when wired.
    #[must_use]
    pub fn sessions(&self) -> Option<&kas_app::SessionService> {
        self.sessions.as_deref()
    }

    /// Project templates, when wired.
    #[must_use]
    pub fn templates(&self) -> Option<&TemplateService> {
        self.templates.as_deref()
    }

    /// Project onboarding, when wired.
    #[must_use]
    pub fn onboarding(&self) -> Option<&OnboardingService> {
        self.onboarding.as_deref()
    }

    /// Coordinator questions, when wired.
    #[must_use]
    pub fn questions(&self) -> Option<&QuestionService> {
        self.questions.as_deref()
    }

    /// Optional reviewer agent, when wired.
    #[must_use]
    pub fn reviewer(&self) -> Option<&ReviewerService> {
        self.reviewer.as_deref()
    }

    /// Forge integration, when wired.
    #[must_use]
    pub fn forge(&self) -> Option<&ForgeService> {
        self.forge.as_deref()
    }

    /// Underlying deps (for permission listing until `AgentService` exposes it).
    #[must_use]
    pub fn deps(&self) -> &Deps {
        &self.deps
    }
}
