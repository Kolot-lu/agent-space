//! Removing an agent: who may go, what is asked first, and what stays.

use super::checkouts::two_repo_project;
use super::*;
use kas_app::testing::{
    FakeCommandRunner, FakeProcessScript, FakeProgressParsers, FakeSettingsRepo, FakeSystemMonitor,
    manual_governor,
};
use kas_app::{
    AppError, CommandDeps, CommandLimits, CommandService, NoopDeliverer, ResolvedSecrets,
    RunCommandRequest, UnsavedWork,
};
use kas_domain::{
    CommandClass, CommandStatus, ProjectId, Task, TaskCommand, TaskId, TaskSpec, TaskTitle,
    WaitMode,
};
use uuid::Uuid;

async fn worker(fx: &Fixture) -> (tempfile::TempDir, AgentService, Agent) {
    spawn_manual_worker(fx).await
}

async fn stored(fx: &Fixture, id: AgentId) -> Agent {
    fx.deps.agents.get(id).await.unwrap().unwrap()
}

async fn stored_as(fx: &Fixture, project: ProjectId, commands: &[AgentCommand]) -> Agent {
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut agent = Agent::new(
        id,
        project,
        AgentName::new(format!("a{}", commands.len())).unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    for command in commands {
        agent.apply(command.clone()).unwrap();
    }
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

async fn worktree_agent(fx: &mut Fixture) -> (super::checkouts::TwoRepos, AgentService, Agent) {
    let repos = two_repo_project(fx, true).await;
    let (service, agent) = spawn_worker(fx, repos.project.id(), PermissionMode::Manual).await;
    let stopped = service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    (repos, service, stopped)
}

fn unsaved(files: &[&str]) -> UnsavedWork {
    UnsavedWork {
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        file_count: u32::try_from(files.len()).unwrap(),
        ..UnsavedWork::default()
    }
}

#[tokio::test]
async fn agents_at_rest_are_removed_and_working_ones_are_told_to_stop() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let service = agents(&fx);
    let fail = AgentCommand::Fail { reason: "x".into() };
    let at_rest = [
        vec![],
        vec![AgentCommand::Stop],
        vec![AgentCommand::Start, AgentCommand::Suspend],
        vec![
            AgentCommand::Start,
            AgentCommand::SessionReady,
            AgentCommand::TurnStarted,
            fail,
        ],
    ];
    for commands in at_rest {
        let agent = stored_as(&fx, project.id(), &commands).await;
        let removal = service
            .remove(ProjectScope::Owner, agent.id(), false)
            .await
            .unwrap();
        assert!(removal.removed, "{}", agent.status().name());
        assert!(stored(&fx, agent.id()).await.is_removed());
    }

    let start = AgentCommand::Start;
    let ready = AgentCommand::SessionReady;
    let turn = AgentCommand::TurnStarted;
    let working = [
        vec![start.clone()],
        vec![start.clone(), ready.clone()],
        vec![start.clone(), ready.clone(), turn.clone()],
        vec![
            start.clone(),
            ready.clone(),
            turn.clone(),
            AgentCommand::PermissionRequested,
        ],
        vec![
            start.clone(),
            ready.clone(),
            turn.clone(),
            AgentCommand::Pause,
        ],
        vec![
            start,
            ready,
            turn,
            AgentCommand::Pause,
            AgentCommand::PauseCompleted,
        ],
    ];
    for commands in working {
        let project_dir = create_project(&fx).await.unwrap();
        let agent = stored_as(&fx, project_dir.1.id(), &commands).await;
        let err = service
            .remove(ProjectScope::Owner, agent.id(), true)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("stop it first"), "{err}");
        assert!(!stored(&fx, agent.id()).await.is_removed());
    }
}

#[tokio::test]
async fn coordinator_is_never_removed() {
    let fx = fixture();
    let (_git, project) = create_project(&fx).await.unwrap();
    let (service, coordinator) = spawn_coordinator(&fx, project.id()).await;
    service
        .stop(ProjectScope::Owner, coordinator.id())
        .await
        .unwrap();
    let err = service
        .remove(ProjectScope::Owner, coordinator.id(), true)
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::Domain(_)), "{err}");
    assert!(!stored(&fx, coordinator.id()).await.is_removed());
}

#[tokio::test]
async fn unsaved_work_is_listed_and_removal_waits_for_confirm() {
    let mut fx = fixture();
    let (repos, service, agent) = worktree_agent(&mut fx).await;
    let checkout = agent.workspace().unwrap().cwd().to_path_buf();
    fx.workspace
        .set_unsaved(checkout.clone(), Ok(unsaved(&["notes.txt"])));

    let asked = service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();
    assert!(!asked.removed);
    assert_eq!(asked.unsaved.len(), 1);
    assert_eq!(asked.unsaved[0].path, checkout);
    assert_eq!(asked.unsaved[0].work.files, ["notes.txt"]);
    assert!(!stored(&fx, agent.id()).await.is_removed());

    let done = service
        .remove(ProjectScope::Owner, agent.id(), true)
        .await
        .unwrap();
    assert!(done.removed);
    assert_eq!(done.unsaved, asked.unsaved);
    assert!(checkout.exists(), "the checkout stays on disk");
    assert_eq!(fx.workspace.removed().len(), 0);
    assert_eq!(
        repos.project.id(),
        stored(&fx, agent.id()).await.project_id()
    );
}

#[tokio::test]
async fn a_checkout_that_cannot_be_read_needs_confirm_too() {
    let mut fx = fixture();
    let (_repos, service, agent) = worktree_agent(&mut fx).await;
    let checkout = agent.workspace().unwrap().cwd().to_path_buf();
    fx.workspace
        .set_unsaved(checkout, Err("broken index".into()));
    let asked = service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();
    assert!(!asked.removed);
    assert!(
        asked.unsaved[0]
            .problem
            .as_deref()
            .unwrap()
            .contains("broken index")
    );
}

#[tokio::test]
async fn unfinished_tasks_lose_the_assignee_and_history_keeps_the_name() {
    let fx = fixture();
    let (_git, service, agent) = worker(&fx).await;
    let task = |number: u128| {
        let mut task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(number)),
            agent.project_id(),
            TaskTitle::new("work").unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        );
        task.assign(Some(agent.id()));
        task
    };
    let open = task(1);
    fx.deps.tasks.save(&open).await.unwrap();
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();

    service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();

    let open = fx.deps.tasks.get(open.id()).await.unwrap().unwrap();
    assert_eq!(open.assignee(), None);
    let kept = service.get(ProjectScope::Owner, agent.id()).await.unwrap();
    assert_eq!(kept.name().as_str(), "worker");
    assert_eq!(service.list(agent.project_id()).await.unwrap(), []);
    assert!(
        fx.bus
            .published()
            .iter()
            .any(|event| matches!(event, AppEvent::AgentDeleted { id } if *id == agent.id()))
    );
}

#[tokio::test]
async fn work_waiting_for_approval_blocks_removal_even_with_confirm() {
    let fx = fixture();
    let (_git, service, agent) = worker(&fx).await;
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    let task = |title: &str, commands: &[TaskCommand]| {
        let mut task = Task::new(
            TaskId::from_uuid(fx.deps.ids.next_uuid()),
            agent.project_id(),
            TaskTitle::new(title).unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        );
        task.assign(Some(agent.id()));
        for command in commands {
            task.apply(*command).unwrap();
        }
        task
    };
    let in_review = [TaskCommand::Start, TaskCommand::SubmitForReview];
    let mut waiting = task("waits for approval", &in_review);
    let blocked = task(
        "blocked in review",
        &[in_review[0], in_review[1], TaskCommand::Block],
    );
    let open = task("still open", &[]);
    for row in [&waiting, &blocked, &open] {
        fx.deps.tasks.save(row).await.unwrap();
    }

    for confirm in [false, true] {
        let err = service
            .remove(ProjectScope::Owner, agent.id(), confirm)
            .await
            .unwrap_err()
            .to_string();
        assert!(err.contains("waits for approval"), "{err}");
        assert!(err.contains("blocked in review"), "{err}");
        assert!(!err.contains("still open"), "{err}");
    }
    assert!(!stored(&fx, agent.id()).await.is_removed());
    for row in [&waiting, &blocked, &open] {
        let kept = fx.deps.tasks.get(row.id()).await.unwrap().unwrap();
        assert_eq!(kept.assignee(), Some(agent.id()));
    }

    waiting.apply(TaskCommand::RequestChanges).unwrap();
    fx.deps.tasks.save(&waiting).await.unwrap();
    let mut blocked = blocked;
    blocked.apply(TaskCommand::Unblock).unwrap();
    blocked.apply(TaskCommand::RequestChanges).unwrap();
    fx.deps.tasks.save(&blocked).await.unwrap();

    let done = service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();
    assert!(done.removed);
}

#[tokio::test]
async fn open_permission_requests_close() {
    let fx = fixture();
    let (_git, service, agent) = worker(&fx).await;
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    let id = PermissionRequestId::from_uuid(fx.deps.ids.next_uuid());
    let request = PermissionRequest::new(
        id,
        agent.id(),
        "shell".into(),
        "run ls".into(),
        allow_options(),
        fx.deps.clock.now(),
    )
    .unwrap();
    fx.deps.permissions.save(&request).await.unwrap();

    service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();

    let closed = fx.deps.permissions.get(id).await.unwrap().unwrap();
    assert_eq!(closed.status(), &PermissionStatus::Cancelled);
}

#[tokio::test]
async fn removed_agent_takes_no_command_and_no_mail() {
    let fx = fixture();
    let (_git, service, agent) = worker(&fx).await;
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();
    let launches = fx.connector.launches().len();

    let prompt = service
        .send_input(ProjectScope::Owner, agent.id(), "hi".into())
        .await;
    assert!(prompt.unwrap_err().to_string().contains("was removed"));
    assert!(service.restart(agent.id()).await.is_err());
    assert!(service.wake(ProjectScope::Owner, agent.id()).await.is_err());
    assert!(
        service
            .remove(ProjectScope::Owner, agent.id(), true)
            .await
            .is_err()
    );
    let mail = mailbox(&fx)
        .send(
            ProjectScope::Owner,
            agent.project_id(),
            Sender::User,
            Recipient::Agent { id: agent.id() },
            MessageKind::Note,
            "s".into(),
            "b".into(),
            None,
        )
        .await;
    assert!(mail.unwrap_err().to_string().contains("was removed"));
    assert_eq!(fx.connector.launches().len(), launches);
}

#[tokio::test]
async fn a_new_agent_takes_the_name_with_its_own_folder() {
    let mut fx = fixture();
    let (repos, service, old) = worktree_agent(&mut fx).await;
    service
        .remove(ProjectScope::Owner, old.id(), false)
        .await
        .unwrap();

    let (_service, new) = spawn_worker(&fx, repos.project.id(), PermissionMode::Manual).await;

    assert_eq!(new.name(), old.name());
    let old_path = old.workspace().unwrap().cwd();
    let new_path = new.workspace().unwrap().cwd();
    assert!(
        new_path.to_string_lossy().contains("worker-2"),
        "{new_path:?}"
    );
    assert_ne!(old_path, new_path);
}

/// One heavy command at a time, which runs until it is killed.
fn command_service(fx: &Fixture) -> Arc<CommandService> {
    let runner = Arc::new(FakeCommandRunner::new());
    runner.push_script(FakeProcessScript::hanging(1));
    let settings: Arc<dyn kas_app::ports::SettingsRepo> = Arc::new(FakeSettingsRepo::new());
    let monitor = Arc::new(FakeSystemMonitor::new());
    monitor.set_admitting_load();
    let deps = CommandDeps {
        runner: runner as _,
        monitor: monitor as _,
        parsers: Arc::new(FakeProgressParsers::new()) as _,
        clock: Arc::clone(&fx.deps.clock),
        ids: Arc::clone(&fx.deps.ids),
        bus: Arc::clone(&fx.deps.bus),
        deliverer: Arc::new(NoopDeliverer) as _,
        agents: Arc::clone(&fx.deps.agents),
        projects: Arc::clone(&fx.deps.projects),
        settings: Arc::clone(&settings),
        storage: None,
        run_logs: None,
        output_bytes: None,
        journal: None,
        history: None,
    };
    CommandService::new(
        deps,
        manual_governor(
            Arc::clone(&settings),
            CommandLimits {
                heavy_cap: 1,
                ..CommandLimits::default()
            },
        ),
    )
}

#[tokio::test]
async fn running_commands_need_confirm_and_all_commands_end() {
    let fx = fixture();
    let (_git, service, agent) = worker(&fx).await;
    let commands = command_service(&fx);
    service.bind_commands(&commands);
    let request = || RunCommandRequest {
        project: agent.project_id(),
        agent: Some(agent.id()),
        argv: vec!["cargo".into(), "test".into()],
        cwd: None,
        class: Some(CommandClass::Test),
        wait: WaitMode::Detached,
        env: Vec::new(),
        secrets: ResolvedSecrets::empty(),
        task: None,
        description: None,
    };
    let first = commands.run(request()).await.unwrap();
    let second = commands.run(request()).await.unwrap();
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    let status = |id| {
        commands
            .get(ProjectScope::Owner, id)
            .unwrap()
            .status()
            .clone()
    };
    assert!(matches!(status(first.id()), CommandStatus::Running { .. }));
    assert!(matches!(status(second.id()), CommandStatus::Queued { .. }));

    let asked = service
        .remove(ProjectScope::Owner, agent.id(), false)
        .await
        .unwrap();
    assert!(!asked.removed);
    assert_eq!(asked.running.len(), 1);
    assert!(matches!(status(second.id()), CommandStatus::Queued { .. }));

    let done = service
        .remove(ProjectScope::Owner, agent.id(), true)
        .await
        .unwrap();
    assert!(done.removed);
    assert!(status(first.id()).is_finished());
    assert!(status(second.id()).is_finished());
}
