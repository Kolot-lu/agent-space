//! Settings, memory, plan and limits wired after crash recovery.

use super::limits;
use super::memory;
use super::plan;
use super::runtime::RuntimeGraph;
use super::services::AppServices;
use super::wiring::{self, Host};
use crate::config::Config;
use crate::embed_jobs::spawn_embed_jobs;
use crate::memory_jobs::spawn_memory_jobs;
use crate::model_catalog_jobs::{wire_account_usage_refresh, wire_model_catalog};
use crate::summary_jobs::spawn_summary_jobs;
use kas_app::{
    CoordinatorService, Deps, ForgeClients, ForgeService, LimitService, ModelCatalogService,
    PlanService, ProviderSetupService, ResourceGovernor, SecretsService, SettingsService,
    TokioDelay,
};
use kas_runtime::OsUserPresence;
use kas_store::Store;
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;

/// Services that must be built after crash recovery.
pub(super) struct AfterRecovery {
    pub settings: Arc<SettingsService>,
    pub provider_setup: Arc<ProviderSetupService>,
    pub model_catalog: Arc<ModelCatalogService>,
    pub memory_stack: memory::MemoryStack,
    pub plan: Arc<PlanService>,
    pub limits: Arc<LimitService>,
    pub data_dir: PathBuf,
    pub local_offset: UtcOffset,
    pub processes: kas_runtime::ProcessTreeSpawner,
}

/// Loads settings, provider setup, memory, plan and limits after crash recovery.
///
/// Starts memory, embed, summary, model-catalog and limit background jobs in the same order
/// as the previous compose body.
///
/// # Errors
/// Returns settings or provider-setup failures.
pub(super) async fn load_after_recovery(
    config: &Config,
    local_offset: UtcOffset,
    host: &Host,
    governor: &Arc<ResourceGovernor>,
    graph: &RuntimeGraph,
    store: &Store,
) -> anyhow::Result<AfterRecovery> {
    let settings = wiring::load_settings(
        store,
        Arc::clone(&host.deps.connector),
        Arc::clone(&host.deps.bus),
        host.fallback.clone(),
    )
    .await?;
    graph.stats.bind_settings(&settings);
    let provider_setup = wiring::build_provider_setup(
        &host.deps,
        Arc::clone(&host.provider_spawner),
        Arc::clone(&host.settings_repo),
        Arc::clone(&host.secrets),
        host.roots.clone(),
        config.data_dir.join(super::PROVIDERS_DIR),
        host.report_missing_adapter,
    )?;
    let model_catalog =
        wire_model_catalog(&host.deps, store, host.connector.as_ref(), &provider_setup);
    wire_account_usage_refresh(&host.deps, store, host.connector.as_ref(), &provider_setup);
    let memory_stack = wire_memory_jobs(config, host, governor, graph, store, &settings)?;
    let plan = plan::build_plan(&host.deps, store);
    let limits = limits::wire_limit_service(
        &host.deps,
        Arc::clone(&graph.agents),
        Arc::clone(&graph.mailbox),
        local_offset,
    );
    Ok(AfterRecovery {
        settings,
        provider_setup,
        model_catalog,
        memory_stack,
        plan,
        limits,
        data_dir: config.data_dir.clone(),
        local_offset,
        processes: host.processes.clone(),
    })
}

fn wire_memory_jobs(
    config: &Config,
    host: &Host,
    governor: &Arc<ResourceGovernor>,
    graph: &RuntimeGraph,
    store: &Store,
    settings: &Arc<SettingsService>,
) -> anyhow::Result<memory::MemoryStack> {
    let memory_stack = memory::build_memory(
        &host.deps,
        store,
        &config.data_dir,
        Arc::clone(settings),
        Arc::clone(&graph.mailbox),
    )?;
    spawn_memory_jobs(
        Arc::clone(&memory_stack.memory),
        host.deps.clone(),
        Arc::clone(governor),
    );
    spawn_embed_jobs(
        Arc::clone(&memory_stack.memory),
        host.deps.clone(),
        Arc::clone(&memory_stack.embedder),
        Arc::clone(governor),
    );
    spawn_summary_jobs(Arc::clone(&memory_stack.memory), Arc::clone(governor));
    Ok(memory_stack)
}

/// Packs the runtime graph and post-recovery services into [`AppServices`].
pub(super) fn assemble_services(
    store: &Store,
    graph: RuntimeGraph,
    governor: Arc<ResourceGovernor>,
    ready: AfterRecovery,
    deps: Deps,
    preview_ports: Option<kas_app::PreviewPorts>,
    wired: super::settings::SettingsWire,
) -> anyhow::Result<AppServices> {
    let transfer = super::transfer::build(store, &deps, &ready.data_dir)?;
    let templates = super::templates::build(
        store,
        &deps,
        &ready,
        &graph,
        &wired.secrets,
        &wired.changesets,
    );
    let preview = super::preview::build(&deps, &graph.agents, store, preview_ports);
    graph.agents.bind_preview(&preview);
    let weak = Arc::downgrade(&preview);
    graph.storage.bind_serving_agents(weak);
    let coordinator = Arc::new(CoordinatorService::new(
        deps,
        Arc::clone(&graph.agents),
        Arc::clone(&graph.mailbox),
        Arc::clone(&ready.settings),
    ));
    coordinator.bind_onboarding(Arc::clone(&wired.onboarding));
    wired.changesets.bind_plan(Arc::clone(&ready.plan));
    let plan_import = Arc::new(kas_app::PlanImportService::new(
        Arc::clone(&ready.plan),
        Arc::new(store.code_map()),
        Arc::new(kas_runtime::GitRepoFiles::new()),
        Arc::clone(&wired.changesets),
    ));
    Ok(AppServices {
        plan_import,
        transfer,
        changesets: wired.changesets,
        onboarding: wired.onboarding,
        tooling: wired.tooling,
        agents: Arc::clone(&graph.agents),
        mailbox: Arc::clone(&graph.mailbox),
        commands: graph.commands,
        governor,
        storage: graph.storage,
        overlap: graph.overlap,
        preview,
        sessions: graph.sessions,
        notify: wired.notify,
        templates,
        panic: graph.panic,
        // Review is built before crash recovery; attach rules once the memory stack exists
        // so `/ui` and `/mcp` share one rules-aware instance.
        review: {
            let review = graph
                .review
                .with_rules(Arc::clone(&ready.memory_stack.rules));
            review.bind_reviewer(Arc::clone(&graph.reviewer));
            review.bind_merge_queue(Arc::clone(&graph.merge_queue));
            graph.merge_queue.bind_review(Arc::clone(&review));
            review.bind_forge(Arc::clone(&wired.forge));
            wired.forge.bind_review(Arc::clone(&review));
            review
        },
        forge: Arc::clone(&wired.forge),
        merge_queue: Arc::clone(&graph.merge_queue),
        checkpoints: graph.checkpoints,
        timeline: graph.timeline,
        reports: graph.reports,
        autonomy: graph.autonomy,
        usage: graph.usage,
        stats: graph.stats,
        reviewer: graph.reviewer,
        secrets: wired.secrets,
        data: graph.data,
        limits: ready.limits,
        settings: Arc::clone(&ready.settings),
        provider_setup: ready.provider_setup,
        model_catalog: ready.model_catalog,
        memory: ready.memory_stack.memory,
        context: ready.memory_stack.context,
        rules: ready.memory_stack.rules,
        questions: wired.questions,
        plan: ready.plan,
        embedder: ready.memory_stack.embedder,
        data_dir: ready.data_dir,
        coordinator,
        local_offset: ready.local_offset,
        processes: ready.processes,
    })
}

/// Builds [`kas_app::QuestionService`] and lets agents file a coordinator's closing question
/// with it.
pub(super) fn build_questions(
    store: &Store,
    host: &Host,
    graph: &RuntimeGraph,
    ready: &AfterRecovery,
) -> Arc<kas_app::QuestionService> {
    let questions = kas_app::QuestionService::new(
        host.deps.clone(),
        Arc::new(store.questions()),
        super::redaction::feed(store, &host.deps),
        Arc::clone(&graph.mailbox),
        Arc::clone(&ready.memory_stack.memory),
        Arc::clone(&ready.memory_stack.rules),
    );
    graph.agents.bind_questions(&questions);
    questions
}

/// Builds [`SecretsService`] once for coordinator delete, `/ui` and `/mcp`.
pub(super) fn build_secrets(
    store: &Store,
    deps: Deps,
    vault: Arc<dyn kas_app::SecretStore>,
) -> Arc<SecretsService> {
    Arc::new(
        SecretsService::new(deps, Arc::new(store.secrets()), vault)
            .with_presence(Arc::new(OsUserPresence)),
    )
}

/// Builds [`ForgeService`] with the GitHub and GitLab clients and the real clock for waits.
///
/// # Errors
/// Returns an error when the HTTP stack of a client cannot start.
pub(super) fn build_forge(
    store: &Store,
    deps: Deps,
    secrets: Arc<SecretsService>,
) -> anyhow::Result<Arc<ForgeService>> {
    let github =
        kas_forge::GitHubClient::new().map_err(|err| anyhow::anyhow!("github client: {err}"))?;
    let gitlab =
        kas_forge::GitLabClient::new().map_err(|err| anyhow::anyhow!("gitlab client: {err}"))?;
    Ok(ForgeService::new(
        deps,
        Arc::new(store.forge_links()),
        secrets,
        ForgeClients::new(Arc::new(github), Arc::new(gitlab)),
        Arc::new(TokioDelay),
    ))
}
