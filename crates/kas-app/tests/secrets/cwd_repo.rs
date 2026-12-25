//! Without an explicit repo, a secret resolves for the repo the command runs in.

use super::support::{Fx, fixture, name, new_secret, secret_value};
use kas_app::testing::save_named_agent;
use kas_app::{AppError, SecretOutcome, SecretRequest};
use kas_domain::{
    AgentId, AgentKind, AgentWorkspace, Repo, RepoCheckout, RepoId, RepoName, SecretScope,
};
use std::path::{Path, PathBuf};

/// Project folder with repos `alpha`, `beta` and `alpha/inner` (nested in alpha).
struct Layout {
    fx: Fx,
    folder: tempfile::TempDir,
    alpha: RepoId,
    beta: RepoId,
    inner: RepoId,
}

impl Layout {
    fn path(&self, relative: &str) -> PathBuf {
        self.folder.path().join(relative)
    }
}

async fn layout() -> Layout {
    let fx = fixture().await;
    let folder = tempfile::tempdir().expect("folder");
    let mut project = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("project");
    let repos: Vec<Repo> = ["alpha", "beta", "alpha/inner"]
        .iter()
        .map(|relative| {
            Repo::new(
                RepoId::from_uuid(fx.deps.ids.next_uuid()),
                fx.project,
                RepoName::new(relative.replace('/', "-")).expect("name"),
                folder.path().join(relative),
                "main".into(),
                None,
                Vec::new(),
            )
            .expect("repo")
        })
        .collect();
    let ids: Vec<RepoId> = repos.iter().map(Repo::id).collect();
    project.set_repos(repos).expect("repos");
    fx.deps.projects.save(&project).await.expect("save");
    Layout {
        fx,
        folder,
        alpha: ids[0],
        beta: ids[1],
        inner: ids[2],
    }
}

async fn secret(fx: &Fx, scope: SecretScope, key: &str, value: &str) {
    fx.service
        .create(
            fx.project,
            new_secret(scope, "default", key),
            secret_value(value),
        )
        .await
        .expect("create");
}

async fn agent_in(fx: &Fx, workspace: AgentWorkspace) -> AgentId {
    let id = save_named_agent(&fx.deps, fx.project, "core-bot", AgentKind::Worker).await;
    let mut agent = fx.deps.agents.get(id).await.expect("get").expect("agent");
    agent.set_workspace(workspace);
    fx.deps.agents.save(&agent).await.expect("save");
    id
}

async fn value(fx: &Fx, agent: AgentId, key: &str, cwd: Option<&Path>) -> Result<String, AppError> {
    let outcome = fx
        .service
        .resolve(SecretRequest {
            project: fx.project,
            agent: Some(agent),
            names: vec![name(key)],
            env: None,
            repo: None,
            cwd: cwd.map(Path::to_path_buf),
            command: Some("echo hi".into()),
        })
        .await?;
    match outcome {
        SecretOutcome::Ready(resolved) => {
            Ok(resolved.iter().next().expect("one").1.expose().to_owned())
        }
        SecretOutcome::NotGranted { .. } => Err(AppError::Validation("not granted".into())),
    }
}

/// `PORT` in every repo with a different value.
async fn ports(at: &Layout) {
    for (repo, port) in [(at.alpha, "1001"), (at.beta, "1002"), (at.inner, "1003")] {
        secret(&at.fx, SecretScope::Repo { repo }, "PORT", port).await;
    }
}

#[tokio::test]
async fn worktree_agent_gets_the_extra_checkouts_value_when_the_command_runs_there() {
    let at = layout().await;
    ports(&at).await;
    let checkouts = tempfile::tempdir().expect("worktrees");
    let own = checkouts.path().join("alpha");
    let extra = checkouts.path().join("beta");
    let workspace = AgentWorkspace::Worktree {
        cwd: own.clone(),
        repo: at.alpha,
        others: vec![RepoCheckout {
            repo: at.beta,
            path: extra.clone(),
        }],
        read_only: Vec::new(),
    };
    let agent = agent_in(&at.fx, workspace).await;
    let fx = &at.fx;
    assert_eq!(
        value(fx, agent, "PORT", Some(&extra.join("src")))
            .await
            .expect("beta"),
        "1002"
    );
    assert_eq!(
        value(fx, agent, "PORT", Some(&own)).await.expect("alpha"),
        "1001"
    );
    assert_eq!(
        value(fx, agent, "PORT", None).await.expect("own folder"),
        "1001"
    );
}

#[tokio::test]
async fn in_place_agent_in_one_repo_never_gets_another_repos_value() {
    let at = layout().await;
    let fx = &at.fx;
    secret(
        fx,
        SecretScope::Repo { repo: at.alpha },
        "ONLY_ALPHA",
        "a-only",
    )
    .await;
    secret(
        fx,
        SecretScope::Repo { repo: at.alpha },
        "SHARED_CFG",
        "a-cfg",
    )
    .await;
    secret(fx, SecretScope::Project, "SHARED_CFG", "project-cfg").await;
    let agent = agent_in(fx, AgentWorkspace::InPlace { cwd: at.path("") }).await;
    let in_beta = at.path("beta");
    let missing = value(fx, agent, "ONLY_ALPHA", Some(&in_beta)).await;
    assert!(
        matches!(missing, Err(AppError::NotFound { .. })),
        "{missing:?}"
    );
    let shared = value(fx, agent, "SHARED_CFG", Some(&in_beta)).await;
    assert_eq!(shared.expect("project value"), "project-cfg");
}

/// Layout with `PORT` in every repo and an agent working in the project folder.
async fn in_place_with_ports() -> (Layout, AgentId) {
    let at = layout().await;
    ports(&at).await;
    let agent = agent_in(&at.fx, AgentWorkspace::InPlace { cwd: at.path("") }).await;
    (at, agent)
}

/// `PORT` for a command run in `relative` under the project folder.
async fn port_in(at: &Layout, agent: AgentId, relative: &str) -> String {
    value(&at.fx, agent, "PORT", Some(&at.path(relative)))
        .await
        .expect(relative)
}

#[tokio::test]
async fn in_place_agent_gets_the_shared_key_of_the_repo_it_runs_in() {
    let (at, agent) = in_place_with_ports().await;
    assert_eq!(port_in(&at, agent, "beta/server").await, "1002");
    // Outside every repo the old rule stays: several repos have the key, so ask for one.
    let outside = value(&at.fx, agent, "PORT", None).await;
    assert!(
        matches!(outside, Err(AppError::Validation(_))),
        "{outside:?}"
    );
}

#[tokio::test]
async fn nested_repo_wins_over_the_repo_around_it() {
    let (at, agent) = in_place_with_ports().await;
    assert_eq!(port_in(&at, agent, "alpha/inner/lib").await, "1003");
    assert_eq!(port_in(&at, agent, "alpha/src").await, "1001");
}
