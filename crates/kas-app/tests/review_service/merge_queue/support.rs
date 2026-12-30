//! Shared fixtures for merge-queue service tests.

use super::super::{Fixture, fixture, seed_coord, seed_worktree_worker, task_in_review};
use kas_app::testing::{
    FakeCommandRunner, FakeMergeQueueRepo, FakeProcessScript, FakeProgressParsers,
    FakeSettingsRepo, FakeSystemMonitor, RecordingDeliverer, SequentialIdGen, manual_governor,
};
use kas_app::{
    AdvanceOutcome, ApproveOutcome, CandidateOutcome, CommandDeps, CommandService, MergeQueueRepo,
    MergeQueueService, ProjectScope, RunCommandRequest,
};
use kas_domain::{CommandStatus, MergeCheck, MergeStep, RepoId, TaskStatus, WaitMode};
use std::sync::Arc;
use uuid::Uuid;

pub(crate) struct QueueFx {
    pub(crate) review_fx: Fixture,
    pub(crate) queue: Arc<MergeQueueService>,
    pub(crate) commands: Arc<CommandService>,
    pub(crate) runner: Arc<FakeCommandRunner>,
    pub(crate) entries: Arc<FakeMergeQueueRepo>,
}

pub(crate) async fn queue_fx() -> QueueFx {
    let review_fx = fixture().await;
    let runner = Arc::new(FakeCommandRunner::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_load(FakeSystemMonitor::admitting_load());
    let settings = Arc::new(FakeSettingsRepo::new());
    let commands = CommandService::new(
        command_deps(&review_fx, &runner, &monitor, &settings),
        manual_governor(
            settings as Arc<dyn kas_app::SettingsRepo>,
            kas_app::CommandLimits::default(),
        ),
    );
    let entries = Arc::new(FakeMergeQueueRepo::new());
    let queue = MergeQueueService::new(
        review_fx.deps.clone(),
        Arc::clone(&entries) as Arc<dyn MergeQueueRepo>,
        Arc::clone(&commands),
        Arc::clone(&review_fx.mailbox),
    );
    queue.bind_review(Arc::clone(&review_fx.review));
    review_fx.review.bind_merge_queue(Arc::clone(&queue));
    QueueFx {
        review_fx,
        queue,
        commands,
        runner,
        entries,
    }
}

fn command_deps(
    review_fx: &Fixture,
    runner: &Arc<FakeCommandRunner>,
    monitor: &Arc<FakeSystemMonitor>,
    settings: &Arc<FakeSettingsRepo>,
) -> CommandDeps {
    CommandDeps {
        runner: Arc::clone(runner) as Arc<dyn kas_app::ports::CommandRunner>,
        monitor: Arc::clone(monitor) as Arc<dyn kas_app::ports::SystemMonitor>,
        parsers: Arc::new(FakeProgressParsers::new()) as Arc<dyn kas_app::ports::ProgressParsers>,
        clock: Arc::clone(&review_fx.deps.clock),
        ids: Arc::new(SequentialIdGen::new()),
        bus: Arc::clone(&review_fx.deps.bus),
        deliverer: Arc::new(RecordingDeliverer::new()) as Arc<dyn kas_app::MessageDeliverer>,
        agents: Arc::clone(&review_fx.deps.agents),
        projects: Arc::clone(&review_fx.deps.projects),
        settings: Arc::clone(settings) as Arc<dyn kas_app::SettingsRepo>,
        storage: None,
        run_logs: None,
        output_bytes: None,
        journal: None,
        history: None,
    }
}

pub(crate) fn app_repo() -> RepoId {
    RepoId::from_uuid(Uuid::from_u128(2))
}

pub(crate) fn check() -> MergeCheck {
    MergeCheck::new("unit".into(), vec!["true".into()]).expect("check")
}

pub(crate) fn cargo_check() -> MergeCheck {
    MergeCheck::new("unit".into(), vec!["cargo".into(), "test".into()]).expect("check")
}

pub(crate) async fn enable_checks(fx: &QueueFx, repo: RepoId) {
    fx.queue
        .set_checks(fx.review_fx.project, repo, vec![check()])
        .await
        .expect("checks");
}

/// A queue fixture with checks enabled on the app repo and an added web repo.
pub(crate) async fn two_repo_fx() -> (QueueFx, RepoId, RepoId) {
    let fx = queue_fx().await;
    let app = app_repo();
    let web = RepoId::from_uuid(uuid::Uuid::from_u128(3));
    add_web_repo(&fx, web).await;
    enable_checks(&fx, app).await;
    enable_checks(&fx, web).await;
    (fx, app, web)
}

pub(crate) fn ready() -> CandidateOutcome {
    CandidateOutcome::Ready {
        commit: "cand".into(),
        target_head: "head".into(),
    }
}

fn script(exit_code: i32, line: &str) -> FakeProcessScript {
    FakeProcessScript {
        lines: vec![line.into()],
        exit_code,
        delay: None,
        rss_bytes: Some(1),
        pid: Some(1),
    }
}

pub(crate) fn ok_script() -> FakeProcessScript {
    script(0, "ok")
}

pub(crate) fn fail_script() -> FakeProcessScript {
    script(1, "error: boom")
}

pub(crate) fn branch_review(branch: &str) -> kas_app::BranchReview {
    kas_app::BranchReview {
        conflicts: Vec::new(),
        uncommitted_files: 0,
        files: Vec::new(),
        commits_ahead: 1,
        target: "main".into(),
        branch: branch.into(),
    }
}

pub(crate) fn push_ready(fx: &QueueFx, script: FakeProcessScript) {
    fx.review_fx.workspace.push_candidate_outcome(Ok(ready()));
    fx.runner.push_script(script);
}

pub(crate) fn push_green(fx: &QueueFx) {
    push_ready(fx, ok_script());
    fx.review_fx
        .workspace
        .push_advance_outcome(Ok(AdvanceOutcome::Advanced));
}

pub(crate) async fn armed() -> QueueFx {
    let fx = queue_fx().await;
    enable_checks(&fx, app_repo()).await;
    fx
}

pub(crate) async fn queued_task(fx: &QueueFx) -> kas_domain::Task {
    let _coord = seed_coord(&fx.review_fx).await;
    let worker = seed_worktree_worker(&fx.review_fx).await;
    fx.review_fx
        .workspace
        .push_branch_review(Ok(branch_review("kas/x/worker")));
    task_in_review(&fx.review_fx, Some(worker.id())).await
}

pub(crate) async fn approve(fx: &QueueFx, task: &kas_domain::Task) -> ApproveOutcome {
    fx.review_fx
        .review
        .approve(ProjectScope::Owner, task.id())
        .await
        .expect("approve")
}

pub(crate) async fn task_status(fx: &QueueFx, task: &kas_domain::Task) -> TaskStatus {
    fx.review_fx
        .tasks
        .get(ProjectScope::Owner, task.id())
        .await
        .expect("task")
        .status()
        .clone()
}

pub(crate) async fn project_root(fx: &QueueFx) -> std::path::PathBuf {
    fx.review_fx
        .deps
        .projects
        .get(fx.review_fx.project)
        .await
        .expect("project")
        .expect("row")
        .root()
        .to_path_buf()
}

pub(crate) async fn run_detached(
    fx: &QueueFx,
    argv: Vec<String>,
    cwd: std::path::PathBuf,
    script: FakeProcessScript,
) -> kas_domain::CommandRun {
    fx.runner.push_script(script);
    fx.commands
        .run(RunCommandRequest {
            project: fx.review_fx.project,
            agent: None,
            argv,
            cwd: Some(cwd),
            class: None,
            wait: WaitMode::Detached,
            env: Vec::new(),
            secrets: kas_app::ResolvedSecrets::empty(),
            task: None,
            description: None,
        })
        .await
        .expect("run")
}

pub(crate) async fn fill_heavy_cap(
    fx: &QueueFx,
) -> (kas_domain::CommandRun, kas_domain::CommandRun) {
    let cwd = project_root(fx).await;
    let argv = vec!["cargo".into(), "test".into()];
    let first = run_detached(
        fx,
        argv.clone(),
        cwd.clone(),
        FakeProcessScript::hanging(31),
    )
    .await;
    let second = run_detached(fx, argv, cwd, FakeProcessScript::hanging(32)).await;
    assert!(matches!(first.status(), CommandStatus::Running { .. }));
    assert!(matches!(second.status(), CommandStatus::Running { .. }));
    (first, second)
}

pub(crate) async fn kill_run(fx: &QueueFx, run: kas_domain::CommandId) {
    let _ = fx
        .commands
        .kill(
            ProjectScope::Owner,
            run,
            kas_domain::Killer::User,
            "stop".into(),
        )
        .await;
}

pub(crate) fn check_run_id(entries: &[kas_domain::MergeEntry]) -> Option<kas_domain::CommandId> {
    entries.iter().find_map(|entry| match entry.step() {
        MergeStep::Checking { run, .. } => *run,
        _ => None,
    })
}

pub(crate) async fn add_web_repo(fx: &QueueFx, web: RepoId) {
    let mut project = fx
        .review_fx
        .deps
        .projects
        .get(fx.review_fx.project)
        .await
        .expect("get")
        .expect("project");
    let mut repos = project.repos().to_vec();
    repos.push(
        kas_domain::Repo::new(
            web,
            fx.review_fx.project,
            kas_domain::RepoName::new("web").expect("name"),
            project.root().join("web"),
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo"),
    );
    project.set_repos(repos).expect("repos");
    fx.review_fx
        .deps
        .projects
        .save(&project)
        .await
        .expect("save");
}
