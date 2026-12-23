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
async fn releasing_all_or_the_last_checkout_removes_snapshots() {
    for repo in [None, Some(true)] {
        let (fx, repos, service, agent) =
            spawned(PermissionMode::Manual, IsolationMode::Worktrees).await;
        let snapshot = snapshot_path(&agent, &repos);
        service
            .release_workspace(agent.id(), repo.map(|_| repos.backend))
            .await
            .unwrap();
        assert!(fx.workspace.removed().contains(&snapshot));
        let saved = agent_row(&service, agent.id()).await;
        assert_eq!(saved.workspace().unwrap().read_only_checkouts(), []);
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
