//! Agent graph, storage, commands, overlap and task-adjacent services wired at compose.

use super::commands::build_command_service;
use super::data;
use crate::overlap_jobs::spawn_overlap_jobs;
use crate::storage_jobs::spawn_storage_jobs;
use kas_app::{
    AgentService, AutonomyService, CheckpointService, CommandService, DataService, Deps,
    MailboxNotifier, MailboxService, MessageDeliverer, OverlapService, PanicService, ReportService,
    ResourceGovernor, ReviewService, SettingsRepo, StorageDeps, StorageMarks, StorageScanner,
    StorageService, TaskService, TimelineService, build_agent_graph,
};
use kas_runtime::FsStorageScanner;
use kas_store::Store;
use std::path::Path;
use std::sync::Arc;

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
    pub data: Arc<DataService>,
}

/// Inputs for [`wire_runtime`].
pub(super) struct RuntimeInput<'a> {
    pub deps: &'a Deps,
    pub store: &'a Store,
    pub settings_repo: Arc<dyn SettingsRepo>,
    pub governor: Arc<ResourceGovernor>,
    pub data_dir: &'a Path,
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
    let reports = Arc::new(ReportService::new(
        input.deps.clone(),
        Arc::new(input.store.reports()),
        Arc::new(input.store.feed()),
        Arc::clone(&mailbox),
        TaskService::new(input.deps.clone()),
    ));
    agents.bind_reports(Arc::clone(&reports));
    let deliverer: Arc<dyn MessageDeliverer> =
        MailboxNotifier::new(Arc::clone(&mailbox), Arc::clone(&input.deps.agents));
    let autonomy = AutonomyService::new(
        input.deps.clone(),
        Arc::new(input.store.autonomy()),
        Arc::new(input.store.feed()),
        Arc::clone(&deliverer),
    );
    reports.bind_autonomy(Arc::clone(&autonomy));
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
    )
    .await?;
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
    let timeline = TimelineService::new(input.deps.clone(), Arc::clone(&commands));
    let data = data::wire_data_service(
        input.store,
        Arc::clone(&input.settings_repo),
        Arc::clone(&input.deps.projects),
        Arc::clone(&input.deps.agents),
    )?;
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
        data,
    })
}

fn wire_storage(
    deps: &Deps,
    store: &Store,
    governor: &Arc<ResourceGovernor>,
    data_dir: &Path,
    deliverer: &Arc<dyn MessageDeliverer>,
) -> Arc<StorageService> {
    StorageService::new(StorageDeps {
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
    })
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
