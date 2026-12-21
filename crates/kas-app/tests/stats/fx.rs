//! Shared fixture for model-stats service tests.

use kas_app::ports::UsageRepo;
use kas_app::testing::{
    FakeUsageRepo, FixedClock, RecordingEventBus, allowed_connector, assign_and_start,
    create_titled_task, deps_with_connector, load_settings, monogram_new_project, sample_model,
    save_named_agent, write_bare_git_dir,
};
use kas_app::{Clock, Deps, ProjectScope, ProjectService, StatsService, TaskService};
use kas_domain::{
    AgentEventKind, AgentId, AgentKind, ProjectId, RoleName, StopReason, Task, TaskCommand,
    TokenUsage, UsageEntry,
};
use std::sync::Arc;
use time::OffsetDateTime;

pub(super) struct Fx {
    pub deps: Deps,
    pub clock: Arc<FixedClock>,
    pub repo: Arc<FakeUsageRepo>,
    pub stats: Arc<StatsService>,
    pub tasks: TaskService,
    pub project: ProjectId,
    _settings: Arc<kas_app::SettingsService>,
    _git: tempfile::TempDir,
}

pub(super) async fn fixture() -> Fx {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let clock = Arc::new(FixedClock::new(
        OffsetDateTime::from_unix_timestamp(1_700_000_000).expect("clock"),
    ));
    let bus = Arc::new(RecordingEventBus::new());
    let connector = allowed_connector();
    let mut deps = deps_with_connector(&bus, &connector);
    deps.clock = Arc::clone(&clock) as Arc<dyn Clock>;
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project("Stats", git.path().to_path_buf()))
        .await
        .expect("project");
    let repo = Arc::new(FakeUsageRepo::with_tasks(Arc::clone(&deps.tasks)));
    let stats = StatsService::new(deps.clone(), Arc::clone(&repo) as Arc<dyn UsageRepo>);
    let settings = load_settings(&connector, &bus).await;
    stats.bind_settings(&settings);
    Fx {
        tasks: TaskService::new(deps.clone()),
        deps,
        clock,
        repo,
        stats,
        project: project.id(),
        _settings: settings,
        _git: git,
    }
}

pub(super) async fn add_project(fx: &Fx, name: &str, dir: &tempfile::TempDir) -> ProjectId {
    write_bare_git_dir(dir.path(), "main");
    ProjectService::new(fx.deps.clone())
        .create(monogram_new_project(name, dir.path().to_path_buf()))
        .await
        .expect("project")
        .id()
}

pub(super) async fn save_agent(fx: &Fx, project: ProjectId, name: &str) -> AgentId {
    save_named_agent(&fx.deps, project, name, AgentKind::Worker).await
}

pub(super) async fn finish_task(
    fx: &Fx,
    project: ProjectId,
    title: &str,
    agent: AgentId,
    tokens: u64,
    with_turns: bool,
) -> Task {
    finish_on(fx, project, title, agent, tokens, with_turns, "opus").await
}

pub(super) async fn finish_on(
    fx: &Fx,
    project: ProjectId,
    title: &str,
    agent: AgentId,
    tokens: u64,
    with_turns: bool,
    model: &str,
) -> Task {
    let task = create_titled_task(&fx.tasks, project, title).await;
    let task = assign_and_start(&fx.tasks, task, agent).await;
    if with_turns {
        let now = fx.clock.now();
        fx.deps
            .event_log
            .append(agent, now, AgentEventKind::Started)
            .await
            .expect("started");
        fx.clock.advance(std::time::Duration::from_mins(1));
        fx.deps
            .event_log
            .append(
                agent,
                fx.clock.now(),
                AgentEventKind::TurnFinished {
                    stop_reason: StopReason::EndTurn,
                },
            )
            .await
            .expect("turn");
    }
    fx.tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::SubmitForReview)
        .await
        .expect("review");
    let done = fx
        .tasks
        .apply(ProjectScope::Owner, task.id(), TaskCommand::Approve)
        .await
        .expect("done");
    if tokens > 0 {
        let choice = sample_model();
        fx.repo
            .append(&UsageEntry::new(
                fx.clock.now(),
                project,
                agent,
                Some(done.id()),
                RoleName::new("core").expect("role"),
                (choice.provider, model.to_owned()),
                TokenUsage {
                    input: tokens,
                    output: 0,
                    cache_read: 0,
                    cache_write: 0,
                },
            ))
            .await
            .expect("ledger");
    }
    done
}
