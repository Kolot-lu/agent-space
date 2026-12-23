//! Shared helpers for UI WebSocket integration tests (feature `testing`).

#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::too_many_lines,
    clippy::unwrap_used
)]

mod archive;
mod changesets;
mod forge;
mod harness;
mod harness_flags;
mod harness_remote;
mod harness_state;
mod merge_queue;
mod notify;
mod reviewer;
mod semantic;
mod sessions;
mod templates;
mod transfer;
mod update;
mod ws;

use crate::DoctorRunner;
use kas_app::ports::{AutonomyRepo, FeedRepo, ReportRepo};
use kas_app::ports::{CommandRunner, ProgressParsers, SystemMonitor};
use kas_app::services::MemoryService;
use kas_app::testing::{
    FakeCommandRunner, FakeEnvFiles, FakeProgressParsers, FakeSecretRepo, FakeSettingsRepo,
    FakeStorageScanner, FakeSystemMonitor, InMemoryStorageMarks, manual_governor,
};
use kas_app::testing::{FakeUsageRepo, InMemoryAutonomyRepo, InMemoryFeedRepo, InMemoryReportRepo};
use kas_app::{
    AgentService, AutonomyService, CommandDeps, CommandLimits, CommandService, CoordinatorService,
    Deps, DoctorReport, MailboxService, MessageDeliverer, ProviderHealth, QuestionRepo,
    QuestionService, ReportService, ResourceGovernor, RulesService, SecretStore, SecretsService,
    SettingsRepo, SettingsService, StatsService, StorageDeps, StorageMarks, StorageScanner,
    StorageService, TaskService, ToolHealth, UsageRepo, UsageService,
};
use kas_domain::{ModelDefaults, ProviderId};
use std::sync::Arc;

pub use ws::{
    CreateListResult, WsStream, connect, create_project_and_await_list, create_spawn_and_list_idle,
    expect_agent_response, expect_agents_list_contains, expect_project_response, expect_success,
    expect_welcome, hello_message, recv_server, recv_server_timeout, request_outcome,
    sample_new_agent, send_client, send_request,
};

/// Builds the same shared [`AgentService`]/[`MailboxService`]/[`CoordinatorService`] and
/// [`SettingsService`] graph `kas-daemon::compose` wires, for tests that need a bare
/// [`crate::UiServer`] without a full `kas-daemon` compose.
///
/// # Panics
/// Panics when loading the in-memory settings repo fails.
pub async fn test_agent_service(
    deps: Deps,
) -> (
    Arc<AgentService>,
    Arc<MailboxService>,
    Arc<CoordinatorService>,
    Arc<SettingsService>,
) {
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let model = kas_app::testing::sample_model();
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            Arc::clone(&deps.connector),
            Arc::clone(&deps.bus),
            ModelDefaults {
                coordinator: model.clone(),
                worker: model,
            },
        )
        .await
        .expect("load settings"),
    );
    let coordinator = Arc::new(CoordinatorService::new(
        deps,
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        Arc::clone(&settings),
    ));
    (agents, mailbox, coordinator, settings)
}

/// Fake command ports returned by [`test_command_service`].
pub struct TestCommands {
    /// Shared command queue service.
    pub service: Arc<CommandService>,
    /// Scripted process runner (tests push scripts before `run`).
    pub runner: Arc<FakeCommandRunner>,
    /// Controllable load sample.
    pub monitor: Arc<FakeSystemMonitor>,
    /// Same governor instance wired into [`Self::service`].
    pub governor: Arc<ResourceGovernor>,
}

/// Builds a [`CommandService`] on fakes for UI harnesses (same ports as kas-app command tests).
#[must_use]
pub fn test_command_service(deps: &Deps, mailbox: &Arc<MailboxService>) -> TestCommands {
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let runner = Arc::new(FakeCommandRunner::new());
    let deliverer: Arc<dyn MessageDeliverer> =
        kas_app::MailboxNotifier::new(Arc::clone(mailbox), Arc::clone(&deps.agents));
    let settings = Arc::new(FakeSettingsRepo::new()) as Arc<dyn SettingsRepo>;
    let governor = manual_governor(Arc::clone(&settings), CommandLimits::default());
    let service = CommandService::new(
        fake_command_deps(
            deps,
            deliverer,
            Arc::clone(&runner),
            Arc::clone(&monitor),
            settings,
        ),
        Arc::clone(&governor),
    );
    TestCommands {
        service,
        runner,
        monitor,
        governor,
    }
}

fn fake_command_deps(
    deps: &Deps,
    deliverer: Arc<dyn MessageDeliverer>,
    runner: Arc<FakeCommandRunner>,
    monitor: Arc<FakeSystemMonitor>,
    settings: Arc<dyn SettingsRepo>,
) -> CommandDeps {
    let parsers = Arc::new(FakeProgressParsers::new()) as Arc<dyn ProgressParsers>;
    CommandDeps {
        clock: Arc::clone(&deps.clock),
        ids: Arc::clone(&deps.ids),
        bus: Arc::clone(&deps.bus),
        agents: Arc::clone(&deps.agents),
        projects: Arc::clone(&deps.projects),
        deliverer,
        runner: runner as Arc<dyn CommandRunner>,
        monitor: monitor as Arc<dyn SystemMonitor>,
        parsers,
        settings,
        storage: None,
        run_logs: None,
        output_bytes: None,
    }
}

/// Storage ports returned by [`test_storage_service`].
pub struct TestStorage {
    /// Shared storage service.
    pub service: Arc<StorageService>,
    /// Planted scan snapshot.
    pub scanner: Arc<FakeStorageScanner>,
}

/// Builds a [`StorageService`] on fakes for UI harnesses.
#[must_use]
pub fn test_storage_service(deps: &Deps, governor: Arc<ResourceGovernor>) -> TestStorage {
    let scanner = Arc::new(FakeStorageScanner::new());
    let service = StorageService::new(StorageDeps {
        projects: Arc::clone(&deps.projects),
        agents: Arc::clone(&deps.agents),
        workspace: Arc::clone(&deps.workspace),
        scanner: Arc::clone(&scanner) as Arc<dyn StorageScanner>,
        marks: Arc::new(InMemoryStorageMarks::new()) as Arc<dyn StorageMarks>,
        clock: Arc::clone(&deps.clock),
        bus: Arc::clone(&deps.bus),
        governor,
        data_dir: std::env::temp_dir().join("kas-server-storage"),
        deliverer: Arc::new(kas_app::NoopDeliverer) as Arc<dyn MessageDeliverer>,
    });
    TestStorage { service, scanner }
}

/// In-memory [`AutonomyService`] for UI harnesses.
#[must_use]
pub fn test_autonomy_service(deps: &Deps, feed: Arc<dyn FeedRepo>) -> Arc<AutonomyService> {
    AutonomyService::new(
        deps.clone(),
        Arc::new(InMemoryAutonomyRepo::new()) as Arc<dyn AutonomyRepo>,
        feed,
        Arc::new(kas_app::NoopDeliverer) as Arc<dyn MessageDeliverer>,
    )
}

/// In-memory [`QuestionService`] for UI harnesses.
#[must_use]
pub fn test_question_service(
    deps: &Deps,
    mailbox: Arc<MailboxService>,
    memory: Arc<MemoryService>,
    rules: Arc<RulesService>,
    feed: Arc<dyn FeedRepo>,
) -> Arc<QuestionService> {
    QuestionService::new(
        deps.clone(),
        Arc::new(kas_app::testing::FakeQuestionRepo::new()) as Arc<dyn QuestionRepo>,
        feed,
        mailbox,
        memory,
        rules,
    )
}

/// In-memory [`SecretsService`] plus the `.env*` fake tests can plant files on.
#[must_use]
pub fn test_secrets_service(
    deps: &Deps,
    store: Arc<dyn SecretStore>,
) -> (Arc<SecretsService>, Arc<FakeEnvFiles>) {
    let files = Arc::new(FakeEnvFiles::new());
    let service = Arc::new(SecretsService::new(
        deps.clone(),
        Arc::new(FakeSecretRepo::new()) as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&files) as Arc<dyn kas_app::EnvFiles>,
        store,
    ));
    (service, files)
}

/// In-memory [`ReportService`] for UI harnesses.
#[must_use]
pub fn test_report_service(deps: &Deps, mailbox: Arc<MailboxService>) -> Arc<ReportService> {
    Arc::new(ReportService::new(
        deps.clone(),
        Arc::new(InMemoryReportRepo::new()) as Arc<dyn ReportRepo>,
        Arc::new(InMemoryFeedRepo::new()) as Arc<dyn FeedRepo>,
        mailbox,
        TaskService::new(deps.clone()),
    ))
}

/// In-memory [`UsageService`] for UI harnesses.
#[must_use]
pub fn test_usage_service(
    deps: &Deps,
    agents: &Arc<AgentService>,
    feed: Arc<dyn FeedRepo>,
) -> Arc<UsageService> {
    let repo = Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&deps.tasks))) as Arc<dyn UsageRepo>;
    let usage = UsageService::new(deps.clone(), repo, feed, time::UtcOffset::UTC);
    usage.bind_agents(agents);
    agents.bind_usage(Arc::clone(&usage));
    usage
}

/// In-memory [`StatsService`] for UI harnesses.
#[must_use]
pub fn test_stats_service(deps: &Deps, settings: &Arc<SettingsService>) -> Arc<StatsService> {
    let repo = Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&deps.tasks))) as Arc<dyn UsageRepo>;
    let stats = StatsService::new(deps.clone(), repo);
    stats.bind_settings(settings);
    stats
}

/// Static doctor runner that reports the fake provider as healthy (WS tests).
#[must_use]
pub fn fake_doctor_runner() -> DoctorRunner {
    Arc::new(|| {
        Box::pin(async {
            DoctorReport {
                providers: vec![ProviderHealth {
                    provider: ProviderId::new("fake").expect("provider"),
                    installed: true,
                    version: Some("fake".into()),
                    logged_in: Some(true),
                    problems: Vec::new(),
                    fix_hint: None,
                }],
                tools: vec![ToolHealth {
                    name: "git".into(),
                    installed: true,
                    version: Some("test".into()),
                    fix_hint: None,
                }],
            }
        })
    })
}

pub use archive::FakeArchive;
pub use changesets::{TestChangesetDeps, TestChangesets, test_changeset_services};
pub use forge::test_forge;
pub use harness::{serve_ui, serve_ui_with};
pub use harness_remote::RemoteOptions;
pub use harness_state::{PreviewFakes, UiHarness};
pub use merge_queue::test_merge_queue;
pub use notify::test_notify_service;
pub use reviewer::test_reviewer_service;
pub use sessions::test_sessions;
pub use templates::{TestTemplateDeps, test_template_service};
pub use transfer::test_transfer_service;
pub use update::{CURRENT_VERSION as UPDATE_TEST_VERSION, UpdateFakes, test_update_service};

/// Connects, sends hello, and waits for welcome.
pub async fn connect_welcomed(url: &str, token: &str, client: &str) -> ws::WsStream {
    let mut stream = connect(url).await;
    send_client(&mut stream, &hello_message(token, client)).await;
    expect_welcome(&mut stream).await;
    stream
}
