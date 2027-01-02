//! Dispatch authenticated UI commands onto application services.

mod account_usage;
mod agents;
mod archive;
mod attachments;
mod autonomy;
mod backup;
mod changesets;
mod checkpoint;
mod commands;
mod context;
mod dispatch;
mod dispatch_projects;
mod folders;
mod forge;
mod git_setup;
mod limits;
mod mailbox;
mod memory;
mod merge_queue;
mod notify;
mod overlap;
mod panic;
mod plan;
mod preview;
mod preview_shots;
mod project_move;
mod projects;
mod prompt_queue;
mod provider_setup;
mod questions;
mod remote;
mod report;
mod repos;
mod resources;
mod review;
mod reviewer;
mod rules;
mod rules_import;
mod secrets;
mod secrets_grants;
mod secrets_rotate;
mod session_guard;
mod sessions;
mod settings;
mod shutdown;
mod stats;
mod storage;
mod templates;
mod timeline;
mod tooling;
mod tooling_skills;
mod transfer;
mod update;
mod usage;

use crate::MemoryService;
use crate::ShutdownHandle;
use crate::UiHost;
use crate::doctor::DoctorRunner;
use crate::mapping;
use kas_app::{
    AgentService, AppError, AppResult, AttachmentService, AutonomyService, ChangesetService,
    CheckpointService, CommandService, ContextService, CoordinatorService, DataService, Deps,
    ForgeService, LimitService, MailboxService, MergeQueueService, ModelCatalogService,
    NotifyService, OnboardingService, OverlapService, PanicService, PlanService, PreviewService,
    ProjectService, ProviderSetupService, QuestionService, RemoteAccessService, ReportService,
    ResourceGovernor, ReviewService, ReviewerService, RulesService, SecretsService, SessionService,
    SettingsService, StatsService, StorageService, TaskService, TemplateService, TimelineService,
    ToolingService, TransferService, UpdateService, UsageService,
};
use kas_domain::{Agent, AgentId, TaskId};
use kas_protocol::{CommandOutput, Outcome};
use std::future::Future;
use std::sync::Arc;

pub(crate) use archive::ArchiveJobs;
use preview::next_client_id;
pub(crate) use session_guard::Session;

/// [`MAX_LIST_LIMIT`] as the `u32` the audit repo takes.
const MAX_LIST_LIMIT_U32: u32 = 500;

/// Cap for [`Command::TailEvents`] / [`Command::ListMessages`] `limit` fields.
const MAX_LIST_LIMIT: usize = 500;

/// Shared handles used while serving one WebSocket connection.
pub(crate) struct Handler {
    deps: Deps,
    projects: ProjectService,
    tasks: TaskService,
    attachments: AttachmentService,
    transfer: Arc<TransferService>,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    commands: Arc<CommandService>,
    panic: Arc<PanicService>,
    review: Arc<ReviewService>,
    checkpoints: Arc<CheckpointService>,
    timeline: Arc<TimelineService>,
    data: Arc<DataService>,
    archive_jobs: Arc<ArchiveJobs>,
    limits: Arc<LimitService>,
    coordinator: Arc<CoordinatorService>,
    settings: Arc<SettingsService>,
    setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    memory: Arc<MemoryService>,
    plan: Arc<PlanService>,
    rules: Arc<RulesService>,
    context: Arc<ContextService>,
    governor: Arc<ResourceGovernor>,
    sessions: Arc<SessionService>,
    storage: Arc<StorageService>,
    overlap: Arc<OverlapService>,
    preview: Arc<PreviewService>,
    preview_client: u64,
    notify: Arc<NotifyService>,
    templates: Arc<TemplateService>,
    merge_queue: Arc<MergeQueueService>,
    forge: Arc<ForgeService>,
    reports: Arc<ReportService>,
    autonomy: Arc<AutonomyService>,
    secrets: Arc<SecretsService>,
    questions: Arc<QuestionService>,
    changesets: Arc<ChangesetService>,
    onboarding: Arc<OnboardingService>,
    tooling: Arc<ToolingService>,
    usage: Arc<UsageService>,
    stats: Arc<StatsService>,
    reviewer: Arc<ReviewerService>,
    remote: Arc<RemoteAccessService>,
    update: Arc<UpdateService>,
    folders: Arc<crate::DeviceFolders>,
    semantic_search: crate::SetSemanticSearch,
    get_semantic_search: crate::GetSemanticSearch,
    doctor: DoctorRunner,
    shutdown: ShutdownHandle,
}

impl Handler {
    /// Builds project/task services; reuses the process-wide agent, mailbox, commands, coordinator
    /// and settings services.
    pub(crate) fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        coordinator: Arc<CoordinatorService>,
        settings: Arc<SettingsService>,
        host: UiHost,
        archive_jobs: Arc<ArchiveJobs>,
    ) -> Self {
        let tasks = TaskService::new(deps.clone());
        tasks.bind_agents(Arc::clone(&agents));
        Self {
            projects: ProjectService::new(deps.clone()),
            tasks,
            attachments: AttachmentService::new(deps.clone()),
            transfer: host.transfer,
            deps,
            agents,
            mailbox,
            commands: host.commands,
            panic: host.panic,
            review: host.review,
            checkpoints: host.checkpoints,
            timeline: host.timeline,
            data: host.data,
            archive_jobs,
            limits: host.limits,
            coordinator,
            settings,
            setup: host.setup,
            model_catalog: host.model_catalog,
            memory: host.memory,
            plan: host.plan,
            rules: host.rules,
            context: host.context,
            governor: host.governor,
            sessions: host.sessions,
            storage: host.storage,
            overlap: host.overlap,
            preview: host.preview,
            preview_client: next_client_id(),
            notify: host.notify,
            templates: host.templates,
            merge_queue: host.merge_queue,
            forge: host.forge,
            reports: host.reports,
            autonomy: host.autonomy,
            secrets: host.secrets,
            questions: host.questions,
            changesets: host.changesets,
            onboarding: host.onboarding,
            tooling: host.tooling,
            usage: host.usage,
            stats: host.stats,
            reviewer: host.reviewer,
            remote: host.remote,
            update: host.update,
            folders: host.folders,
            semantic_search: host.set_semantic_search,
            get_semantic_search: host.get_semantic_search,
            doctor: host.doctor,
            shutdown: host.shutdown,
        }
    }

    async fn with_task<F, Fut>(&self, task: kas_protocol::TaskId, f: F) -> Outcome
    where
        F: FnOnce(TaskId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        match mapping::parse_task_id(&task) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }

    /// Parses `project`, ensures it exists, then runs `f`.
    pub(super) async fn with_project_id<F, Fut>(
        &self,
        project: kas_protocol::ProjectId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        let id = match mapping::parse_project_id(&project) {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        match self.projects.get(id).await {
            Ok(_) => f(id).await,
            Err(err) => failure(err),
        }
    }

    async fn with_agent_id<F, Fut>(&self, agent: kas_protocol::AgentId, f: F) -> Outcome
    where
        F: FnOnce(AgentId) -> Fut,
        Fut: Future<Output = Outcome>,
    {
        match mapping::parse_agent_id(&agent) {
            Ok(id) => f(id).await,
            Err(error) => Outcome::Failure { error },
        }
    }

    async fn agent_mutation<F, Fut>(&self, agent: kas_protocol::AgentId, f: F) -> Outcome
    where
        F: FnOnce(AgentId) -> Fut,
        Fut: Future<Output = AppResult<Agent>>,
    {
        self.with_agent_id(agent, |id| async move { map_agent(f(id).await) })
            .await
    }
}

pub(super) fn capped_limit(limit: u32) -> usize {
    usize::try_from(limit)
        .unwrap_or(MAX_LIST_LIMIT)
        .min(MAX_LIST_LIMIT)
}

fn map_agent(result: AppResult<Agent>) -> Outcome {
    match result {
        Ok(agent) => agent_ok(&agent),
        Err(err) => failure(err),
    }
}

pub(super) fn map_project(result: AppResult<kas_domain::Project>) -> Outcome {
    match result {
        Ok(project) => project_saved(&project),
        Err(err) => failure(err),
    }
}

pub(super) fn domain_failure(err: kas_domain::DomainError) -> Outcome {
    Outcome::Failure {
        error: mapping::api_error(AppError::Domain(err)),
    }
}

pub(super) fn agent_ok(agent: &Agent) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Agent {
            agent: mapping::agent(agent),
        },
    }
}

pub(super) fn done() -> Outcome {
    Outcome::Success {
        output: CommandOutput::Done,
    }
}

pub(super) fn project_saved(project: &kas_domain::Project) -> Outcome {
    Outcome::Success {
        output: CommandOutput::Project {
            project: mapping::project(project),
        },
    }
}

pub(super) fn failure(err: AppError) -> Outcome {
    Outcome::Failure {
        error: mapping::api_error(err),
    }
}

pub(super) fn mapped<T>(result: AppResult<T>, ok: impl FnOnce(T) -> CommandOutput) -> Outcome {
    match result {
        Ok(value) => Outcome::Success { output: ok(value) },
        Err(err) => failure(err),
    }
}
