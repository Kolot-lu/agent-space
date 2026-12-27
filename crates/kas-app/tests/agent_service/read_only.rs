//! Read-only repo snapshots: spawn, release, launch dirs and the edit-refusal guard.

use super::checkouts::{TwoRepos, two_repo_project};
use super::*;
use kas_domain::{AgentWorkspace, IsolationMode, RepoAccess};

fn core() -> RoleName {
    RoleName::new("core").unwrap()
}

/// Backend is written by `core`; frontend is only readable by `core`.
async fn read_frontend(fx: &mut Fixture) -> TwoRepos {
    let repos = two_repo_project(fx, true).await;
    ProjectService::new(fx.deps.clone())
        .set_repo_access(
            repos.project.id(),
            repos.frontend,
            &core(),
            RepoAccess::Read,
        )
        .await
        .unwrap();
    repos
}

async fn spawned(
    mode: PermissionMode,
    isolation: IsolationMode,
) -> (Fixture, TwoRepos, AgentService, Agent) {
    let mut fx = fixture();
    let repos = read_frontend(&mut fx).await;
    if isolation == IsolationMode::InPlace {
        ProjectService::new(fx.deps.clone())
            .set_isolation(repos.project.id(), isolation)
            .await
            .unwrap();
    }
    let (service, agent) = spawn_worker(&fx, repos.project.id(), mode).await;
    (fx, repos, service, agent)
}

fn snapshot_path(agent: &Agent, repos: &TwoRepos) -> std::path::PathBuf {
    let found = agent.workspace().unwrap().read_only_checkouts();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].repo, repos.frontend);
    found[0].path.clone()
}

async fn first_prompt(fx: &Fixture, service: &AgentService, agent: &Agent) -> String {
    service
        .send_input(ProjectScope::Owner, agent.id(), "hi".into())
        .await
        .unwrap();
    fx.connector.session(agent.id()).unwrap().record().prompts[0].clone()
}

#[tokio::test]
async fn spawn_creates_detached_snapshot_and_launch_read_dir() {
    let (fx, repos, service, agent) =
        spawned(PermissionMode::Manual, IsolationMode::Worktrees).await;
    let snapshot = snapshot_path(&agent, &repos);
    assert!(snapshot.to_string_lossy().ends_with(".ro"), "{snapshot:?}");
    let workspace = agent.workspace().unwrap();
    assert_eq!(workspace.checkouts().len(), 1, "snapshot is not a checkout");
    assert!(workspace.checkout_of(repos.frontend).is_none());
    let calls = fx.workspace.snapshot_calls();
    assert_eq!((calls.len(), calls[0].1.as_str()), (1, "main"));
    let launch = fx
        .connector
        .launches()
        .into_iter()
        .find(|item| item.agent_id == agent.id())
        .unwrap();
    assert_eq!(launch.read_dirs, vec![snapshot]);
    assert_eq!(launch.extra_dirs, Vec::<std::path::PathBuf>::new());
    assert!(service.spawn_warning(agent.id()).is_none());
    let prompt = first_prompt(&fx, &service, &agent).await;
    assert!(prompt.starts_with("Read-only: frontend → "), "{prompt}");
    assert!(prompt.contains("do not edit; changes there are never merged"));
}

#[tokio::test]
async fn dirty_snapshot_is_reported_in_the_spawn_warning() {
    let mut fx = fixture();
    let repos = read_frontend(&mut fx).await;
    fx.workspace.keep_next_snapshot_dirty();
    let (service, agent) = spawn_worker(&fx, repos.project.id(), PermissionMode::Manual).await;
    let warning = service.spawn_warning(agent.id()).expect("warning");
    assert!(warning.contains("frontend") && warning.contains("not refreshed"));
}

#[tokio::test]
async fn in_place_agent_gets_no_snapshot_only_a_line() {
    let (fx, _repos, service, agent) =
        spawned(PermissionMode::Manual, IsolationMode::InPlace).await;
    assert!(matches!(
        agent.workspace(),
        Some(AgentWorkspace::InPlace { .. })
    ));
    assert_eq!(fx.workspace.snapshot_calls(), []);
    let prompt = first_prompt(&fx, &service, &agent).await;
    assert!(prompt.contains("not available") && prompt.contains("frontend"));
}

#[tokio::test]
async fn releasing_all_or_the_last_checkout_keeps_snapshots() {
    for repo in [None, Some(true)] {
        let (fx, repos, service, agent) =
            spawned(PermissionMode::Manual, IsolationMode::Worktrees).await;
        let snapshot = snapshot_path(&agent, &repos);
        service
            .release_workspace(agent.id(), repo.map(|_| repos.backend))
            .await
            .unwrap();
        assert!(!fx.workspace.removed().contains(&snapshot));
        let saved = agent_row(&service, agent.id()).await;
        assert_eq!(snapshot_path(&saved, &repos), snapshot);
    }
}

async fn refusal_fixture(
    mode: PermissionMode,
) -> (Fixture, AgentService, Agent, std::path::PathBuf) {
    let (fx, repos, service, agent) = spawned(mode, IsolationMode::Worktrees).await;
    let snapshot = snapshot_path(&agent, &repos);
    // A turn must be open before the provider can ask for permission.
    service
        .send_input(ProjectScope::Owner, agent.id(), "go".into())
        .await
        .unwrap();
    (fx, service, agent, snapshot)
}

async fn ask(
    fx: &Fixture,
    agent: &Agent,
    title: &str,
    paths: Vec<std::path::PathBuf>,
) -> PermissionRequest {
    let id = fx
        .connector
        .session(agent.id())
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: title.into(),
            description: format!("{title} a file"),
            options: allow_options(),
            mcp_server: None,
            paths,
        })
        .await
        .unwrap();
    fx.deps.permissions.get(id).await.unwrap().unwrap()
}

#[tokio::test]
async fn edit_inside_snapshot_is_refused_in_every_mode() {
    for mode in [
        PermissionMode::Manual,
        PermissionMode::AcceptEdits,
        PermissionMode::Auto,
    ] {
        let (fx, _service, agent, snapshot) = refusal_fixture(mode).await;
        let request = ask(&fx, &agent, "Edit", vec![snapshot.join("src/lib.rs")]).await;
        assert!(
            matches!(
                request.status(),
                PermissionStatus::Answered { option_id, by: Answerer::Policy } if option_id == "reject"
            ),
            "{mode:?}: {:?}",
            request.status()
        );
        let events = fx.deps.event_log.tail(agent.id(), 0, 50).await.unwrap();
        assert!(
            format!("{events:?}").contains("is read-only for core"),
            "{mode:?}"
        );
    }
}

#[tokio::test]
async fn reads_and_edits_outside_the_snapshot_are_not_refused() {
    let (fx, _service, agent, snapshot) = refusal_fixture(PermissionMode::Auto).await;
    let read = ask(&fx, &agent, "Read", vec![snapshot.join("src/lib.rs")]).await;
    assert!(matches!(
        read.status(),
        PermissionStatus::Answered { option_id, .. } if option_id == "allow"
    ));
    let outside = ask(
        &fx,
        &agent,
        "Edit",
        vec![std::path::PathBuf::from("/elsewhere/a.rs")],
    )
    .await;
    assert!(matches!(
        outside.status(),
        PermissionStatus::Answered { option_id, .. } if option_id == "allow"
    ));
    let unknown = ask(&fx, &agent, "Edit", Vec::new()).await;
    assert!(matches!(
        unknown.status(),
        PermissionStatus::Answered { option_id, .. } if option_id == "allow"
    ));
}

#[tokio::test]
async fn mode_switch_keeps_pending_edit_when_agent_has_snapshot() {
    let (fx, service, agent, snapshot) = refusal_fixture(PermissionMode::Manual).await;
    let allow_only = vec![allow_options().remove(0)];
    let edit_id = fx
        .connector
        .session(agent.id())
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: "Edit".into(),
            description: "Edit a file".into(),
            options: allow_only,
            mcp_server: None,
            paths: vec![snapshot.join("a.rs")],
        })
        .await
        .unwrap();
    service
        .set_permission_mode(ProjectScope::Owner, agent.id(), PermissionMode::Auto)
        .await
        .unwrap();
    let edit = fx.deps.permissions.get(edit_id).await.unwrap().unwrap();
    assert!(matches!(edit.status(), PermissionStatus::Pending));
}

/// Sets `core`'s access to both repos of a two-repo project.
async fn choose(fx: &mut Fixture, backend: RepoAccess, frontend: RepoAccess) -> TwoRepos {
    let repos = two_repo_project(fx, true).await;
    let projects = ProjectService::new(fx.deps.clone());
    for (repo, access) in [(repos.backend, backend), (repos.frontend, frontend)] {
        projects
            .set_repo_access(repos.project.id(), repo, &core(), access)
            .await
            .unwrap();
    }
    repos
}

#[tokio::test]
async fn a_role_that_only_reads_starts_in_the_snapshot_without_a_branch() {
    let mut fx = fixture();
    let repos = choose(&mut fx, RepoAccess::Read, RepoAccess::None).await;
    let (service, agent) = spawn_worker(&fx, repos.project.id(), PermissionMode::Manual).await;
    let workspace = agent.workspace().unwrap();
    assert!(matches!(workspace, AgentWorkspace::ReadOnly { .. }));
    assert_eq!(workspace.checkouts(), []);
    let snapshot = &workspace.read_only_checkouts()[0];
    assert_eq!(snapshot.repo, repos.backend);
    assert_eq!(workspace.cwd(), snapshot.path);
    assert_eq!(fx.workspace.created(), []);

    let refused = service
        .request_workspace(agent.id(), Some(repos.backend), None)
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("may not write"), "{refused}");
    let released = service.release_workspace(agent.id(), None).await.unwrap();
    assert_eq!(released, []);
}

#[tokio::test]
async fn a_role_with_no_access_cannot_start() {
    let mut fx = fixture();
    let repos = choose(&mut fx, RepoAccess::None, RepoAccess::None).await;
    let service = agents(&fx);
    let error = service
        .spawn(
            repos.project.id(),
            AgentName::new("worker").unwrap(),
            core(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("role core"), "{error}");
    assert!(error.contains("Repositories"), "{error}");
    assert_eq!(fx.workspace.created(), []);
}

#[tokio::test]
async fn a_repo_set_to_read_or_none_cannot_be_requested_for_writing() {
    for access in [RepoAccess::Read, RepoAccess::None] {
        let mut fx = fixture();
        let repos = choose(&mut fx, RepoAccess::Write, access).await;
        let (service, agent) = spawn_worker(&fx, repos.project.id(), PermissionMode::Manual).await;
        let refused = service
            .request_workspace(agent.id(), Some(repos.frontend), None)
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("may not write"), "{refused}");
    }
}

async fn release_all(access: RepoAccess) -> (Fixture, TwoRepos, AgentService, Agent) {
    let mut fx = fixture();
    let repos = choose(&mut fx, RepoAccess::Write, access).await;
    let (service, agent) = spawn_worker(&fx, repos.project.id(), PermissionMode::Manual).await;
    service.release_workspace(agent.id(), None).await.unwrap();
    let saved = agent_row(&service, agent.id()).await;
    (fx, repos, service, saved)
}

#[tokio::test]
async fn releasing_everything_leaves_a_folder_without_write_access() {
    let (_fx, repos, service, agent) = release_all(RepoAccess::None).await;
    let workspace = agent.workspace().unwrap();
    assert!(matches!(workspace, AgentWorkspace::ReadOnly { .. }));
    assert_eq!(workspace.checkouts(), []);
    assert_eq!(workspace.read_only_checkouts(), []);
    let cwd = workspace.cwd().to_path_buf();
    assert_ne!(cwd, repos.project.root());
    assert!(cwd.is_dir(), "{cwd:?}");
    assert!(cwd.parent().unwrap().ends_with("idle"), "{cwd:?}");

    let path = service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    let saved = agent_row(&service, agent.id()).await;
    let workspace = saved.workspace().unwrap();
    assert!(matches!(workspace, AgentWorkspace::Worktree { .. }));
    assert_eq!(workspace.cwd(), path);
}

#[tokio::test]
async fn releasing_everything_keeps_the_read_only_snapshots() {
    let (fx, repos, service, agent) = release_all(RepoAccess::Read).await;
    let workspace = agent.workspace().unwrap();
    assert!(matches!(workspace, AgentWorkspace::ReadOnly { .. }));
    let snapshot = snapshot_path(&agent, &repos);
    assert_eq!(workspace.cwd(), snapshot);
    assert!(!fx.workspace.removed().contains(&snapshot));

    service
        .request_workspace(agent.id(), None, None)
        .await
        .unwrap();
    let saved = agent_row(&service, agent.id()).await;
    assert_eq!(snapshot_path(&saved, &repos), snapshot);
}

#[tokio::test]
async fn the_idle_folder_goes_with_a_stopped_agent_and_returns_with_it() {
    let (_fx, _repos, service, agent) = release_all(RepoAccess::None).await;
    let cwd = agent.workspace().unwrap().cwd().to_path_buf();
    service.stop(ProjectScope::Owner, agent.id()).await.unwrap();
    assert!(!cwd.exists(), "{cwd:?}");
    service.restart(agent.id()).await.unwrap();
    assert!(cwd.is_dir(), "{cwd:?}");
}
