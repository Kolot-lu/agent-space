//! Agent graph, storage, commands, overlap and task-adjacent services wired at compose.

use super::commands::build_command_service;
use super::data;
use crate::overlap_jobs::spawn_overlap_jobs;
use crate::storage_jobs::spawn_storage_jobs;
use kas_app::{
    AgentService, AutonomyService, CheckpointService, CommandService, DataService, Deps,
    MailboxNotifier, MailboxService, MergeQueueService, MessageDeliverer, OverlapService,
    PanicService, ReportService, ResourceGovernor, ReviewService, ReviewerService, SessionService,
    SettingsRepo, StatsService, StorageDeps, StorageMarks, StorageScanner, StorageService,
    TaskService, TimelineService, UsageService, build_agent_graph,
};
use kas_runtime::FsStorageScanner;
use kas_store::Store;
use std::path::Path;
use std::sync::Arc;
use time::UtcOffset;

/// Services built after the resource governor and before crash recovery.
pub(super) struct RuntimeGraph {
    pub agents: Arc<AgentService>,
    pub mailbox: Arc<MailboxService>,
    pub commands: Arc<CommandService>,
    pub storage: Arc<StorageService>,
    pub overlap: Arc<OverlapService>,
    pub panic: Arc<PanicService>,
    pub review: Arc<ReviewService>,
    pub checkpoints: Arc<CheckpointService>,
    pub timeline: Arc<TimelineService>,
    pub reports: Arc<ReportService>,
    pub autonomy: Arc<AutonomyService>,
    pub usage: Arc<UsageService>,
    pub stats: Arc<StatsService>,
    pub reviewer: Arc<ReviewerService>,
    pub data: Arc<DataService>,
    pub merge_queue: Arc<MergeQueueService>,
    pub sessions: Arc<SessionService>,
}

/// Inputs for [`wire_runtime`].
pub(super) struct RuntimeInput<'a> {
    pub deps: &'a Deps,
    pub store: &'a Store,
    pub settings_repo: Arc<dyn SettingsRepo>,
    pub governor: Arc<ResourceGovernor>,
    pub data_dir: &'a Path,
    pub local_offset: UtcOffset,
}

/// Builds the agent graph, storage, commands, overlap and task-adjacent services.
///
/// Starts the command ticker, overlap jobs, storage jobs and the daily backup loop in that
/// order. Checkpoint prune is started by the caller after this returns.
///
/// # Errors
/// Returns command-service or data-service wiring failures.
pub(super) async fn wire_runtime(input: RuntimeInput<'_>) -> anyhow::Result<RuntimeGraph> {
    let (agents, mailbox) = build_agent_graph(input.deps.clone());
    let tasks = TaskService::new(input.deps.clone());
    let reports = Arc::new(ReportService::new(
        input.deps.clone(),
        super::redaction::reports(input.store, input.deps),
        super::redaction::feed(input.store, input.deps),
        Arc::clone(&mailbox),
        tasks.clone(),
    ));
    agents.bind_reports(Arc::clone(&reports));
    let deliverer: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(&mailbox), Arc::clone(&input.deps.agents));
    let autonomy = AutonomyService::new(
        input.deps.clone(),
        Arc::new(input.store.autonomy()),
        super::redaction::feed(input.store, input.deps),
        Arc::clone(&deliverer),
    );
    reports.bind_autonomy(Arc::clone(&autonomy));
    let usage = UsageService::new(
        input.deps.clone(),
        Arc::new(input.store.usage()),
        super::redaction::feed(input.store, input.deps),
        input.local_offset,
    );
    usage.bind_agents(&agents);
    let output_bytes = bind_output_bytes(input.store, &usage);
    agents.bind_usage(Arc::clone(&usage));
    reports.bind_usage(Arc::clone(&usage));
    spawn_usage_backfill(input.deps.clone(), Arc::clone(&usage));
    let stats = StatsService::new(input.deps.clone(), Arc::new(input.store.usage()));
    let storage = wire_storage(
        input.deps,
        input.store,
        &input.governor,
        input.data_dir,
        &deliverer,
    );
    agents.bind_storage(Arc::clone(&storage));
    let commands = build_command_service(
        input.deps,
        Arc::clone(&deliverer),
        Arc::clone(&input.settings_repo),
        Arc::clone(&storage),
        Arc::clone(&input.governor),
        input.data_dir,
        output_bytes,
    )
    .await?;
    if let Some(redaction) = super::redaction::bound(input.deps) {
        commands.bind_redaction(Arc::clone(&redaction));
        agents.bind_redaction(redaction);
    }
    let overlap = wire_overlap(input.deps, deliverer, &input.governor);
    spawn_storage_jobs(Arc::clone(&storage));
    tracing::info!(
        profile = input.governor.budget().profile.as_str(),
        heavy_cap = input.governor.budget().heavy_cap,
        "resource governor ready"
    );
    let panic = PanicService::new(Arc::clone(&agents), Arc::clone(&commands));
    let (checkpoints, review) = wire_task_services(input.deps, &agents, &mailbox);
    let review = review.with_autonomy(Arc::clone(&autonomy));
    let merge_queue = wire_merge_queue(&input, &commands, &mailbox, &review);
    let reviewer = wire_reviewer(&input, &mailbox, &autonomy, &reports, &review, &tasks);
    let timeline = TimelineService::new(input.deps.clone(), Arc::clone(&commands));
    let data = data::wire_data_service(
        input.store,
        Arc::clone(&input.settings_repo),
        Arc::clone(&input.deps.projects),
        Arc::clone(&input.deps.agents),
        input.deps.redaction.get().cloned(),
        Arc::clone(&input.deps.bus),
    )?;
    let sessions = super::sessions::build(&input, &agents, &mailbox).await?;
    Ok(RuntimeGraph {
        agents,
        mailbox,
        commands,
        storage,
        overlap,
        panic,
        review,
        checkpoints,
        timeline,
        reports,
        autonomy,
        usage,
        stats,
        reviewer,
        data,
        merge_queue,
        sessions,
    })
}

fn spawn_usage_backfill(deps: Deps, usage: Arc<UsageService>) {
    tokio::spawn(async move {
        let Ok(projects) = deps.projects.list().await else {
            return;
        };
        for project in projects {
            if let Err(err) = usage.backfill(project.id()).await {
                tracing::warn!(project = %project.id(), %err, "usage backfill failed");
            }
        }
    });
}

fn bind_output_bytes(
    store: &Store,
    usage: &UsageService,
) -> Arc<dyn kas_app::ports::OutputBytesRepo> {
    let output_bytes: Arc<dyn kas_app::ports::OutputBytesRepo> = Arc::new(store.output_bytes());
    usage.bind_output_bytes(Arc::clone(&output_bytes));
    output_bytes
}

fn wire_storage(
    deps: &Deps,
    store: &Store,
    governor: &Arc<ResourceGovernor>,
    data_dir: &Path,
    deliverer: &Arc<dyn MessageDeliverer>,
) -> Arc<StorageService> {
    let storage = StorageService::new(StorageDeps {
        projects: Arc::clone(&deps.projects),
        agents: Arc::clone(&deps.agents),
        workspace: Arc::clone(&deps.workspace),
        scanner: Arc::new(FsStorageScanner::new()) as Arc<dyn StorageScanner>,
        marks: Arc::new(store.storage_marks()) as Arc<dyn StorageMarks>,
        clock: Arc::clone(&deps.clock),
        bus: Arc::clone(&deps.bus),
        governor: Arc::clone(governor),
        data_dir: data_dir.to_path_buf(),
        deliverer: Arc::clone(deliverer),
    });
    storage.bind_build_budget_store(Arc::new(store.settings()));
    storage
}

fn wire_overlap(
    deps: &Deps,
    deliverer: Arc<dyn MessageDeliverer>,
    governor: &Arc<ResourceGovernor>,
) -> Arc<OverlapService> {
    let overlap = OverlapService::new(deps.clone(), deliverer);
    spawn_overlap_jobs(Arc::clone(&overlap), deps.clone(), Arc::clone(governor));
    overlap
}

fn wire_merge_queue(
    input: &RuntimeInput<'_>,
    commands: &Arc<CommandService>,
    mailbox: &Arc<MailboxService>,
    review: &Arc<ReviewService>,
) -> Arc<MergeQueueService> {
    let merge_queue = MergeQueueService::new(
        input.deps.clone(),
        Arc::new(input.store.merge_queue()),
        Arc::clone(commands),
        Arc::clone(mailbox),
    );
    merge_queue.bind_review(Arc::clone(review));
    review.bind_merge_queue(Arc::clone(&merge_queue));
    merge_queue
}

fn wire_reviewer(
    input: &RuntimeInput<'_>,
    mailbox: &Arc<MailboxService>,
    autonomy: &Arc<AutonomyService>,
    reports: &Arc<ReportService>,
    review: &Arc<ReviewService>,
    tasks: &TaskService,
) -> Arc<ReviewerService> {
    let reviewer = ReviewerService::new(
        input.deps.clone(),
        Arc::new(input.store.reviews()),
        super::redaction::feed(input.store, input.deps),
        Arc::clone(mailbox),
        Arc::clone(autonomy),
    );
    tasks.bind_reviewer(Arc::clone(&reviewer));
    review.bind_reviewer(Arc::clone(&reviewer));
    reports.bind_reviewer(Arc::clone(&reviewer));
    reviewer
}

/// Builds checkpoint and review services that sit on task completion.
fn wire_task_services(
    deps: &Deps,
    agents: &Arc<AgentService>,
    mailbox: &Arc<MailboxService>,
) -> (Arc<CheckpointService>, Arc<ReviewService>) {
    let checkpoints = CheckpointService::new(deps.clone(), Arc::clone(agents), Arc::clone(mailbox));
    let review = ReviewService::new(deps.clone(), Arc::clone(mailbox))
        .with_checkpoints(Arc::clone(&checkpoints));
    (checkpoints, review)
}
