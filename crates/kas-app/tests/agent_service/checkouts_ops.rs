//! Release, sync and first-prompt Repos line for multi-repo agents.

use super::checkouts::{spawn_core, two_repo_project};
use super::workspace::bind_storage;
use super::*;
use kas_app::ScanSnapshot;
use kas_app::testing::scanned;
use kas_domain::{KeepReason, StorageClass, StorageItemKind};

async fn spawned_pair(fx: &mut Fixture) -> (super::checkouts::TwoRepos, AgentService, Agent) {
    let repos = two_repo_project(fx, true).await;
    let (service, agent) = spawn_core(fx, repos.project.id()).await;
    (repos, service, agent)
}

#[tokio::test]
async fn release_one_repo_and_cwd_moves() {
    let mut fx = fixture();
    let (repos, service, agent) = spawned_pair(&mut fx).await;
    let released = service
        .release_workspace(agent.id(), Some(repos.backend))
        .await
        .unwrap();
    assert_eq!(released.len(), 1);
    let saved = agent_row(&service, agent.id()).await;
    assert_eq!(
        saved.workspace().unwrap().cwd(),
        saved
            .workspace()
            .unwrap()
            .checkout_of(repos.frontend)
            .unwrap()
    );
    service.release_workspace(agent.id(), None).await.unwrap();
    let saved = agent_row(&service, agent.id()).await;
    assert_eq!(saved.workspace().unwrap().cwd(), repos.project.root());
    assert_eq!(
        saved.workspace().unwrap().checkouts(),
        Vec::<kas_domain::RepoCheckout>::new()
    );
}

#[tokio::test]
async fn sync_returns_an_outcome_per_repo() {
    let mut fx = fixture();
    let (repos, service, agent) = spawned_pair(&mut fx).await;
    let outcomes = service.sync_workspace(agent.id(), None).await.unwrap();
    assert_eq!(outcomes.len(), 2);
    assert_eq!(fx.workspace.synced().len(), 2);
    let one = service
        .sync_workspace(agent.id(), Some(repos.frontend))
        .await
        .unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].repo, repos.frontend);
}

#[tokio::test]
async fn first_prompt_lists_repos_only_with_two_checkouts() {
    let mut fx = fixture();
    let (_repos, service, agent) = spawned_pair(&mut fx).await;
    service
        .send_input(ProjectScope::Owner, agent.id(), "hello".into())
        .await
        .unwrap();
    let prompt = fx.connector.session(agent.id()).unwrap().record().prompts[0].clone();
    assert!(prompt.starts_with("Repos: "), "{prompt}");
    assert!(prompt.contains("(cwd)"), "{prompt}");
    assert!(prompt.contains("hello"), "{prompt}");

    let fx = fixture();
    let (_git, _service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "do the thing").await;
    let prompt = fx.connector.session(agent.id()).unwrap().record().prompts[0].clone();
    assert_eq!(prompt, "do the thing");
}

#[tokio::test]
async fn second_checkout_counts_as_attached() {
    let mut fx = fixture();
    let (repos, service, agent) = spawned_pair(&mut fx).await;
    let frontend = agent
        .workspace()
        .unwrap()
        .checkout_of(repos.frontend)
        .unwrap()
        .to_path_buf();
    let bound = bind_storage(&fx, &service);
    let rel = format!(
        "worktrees/worker/{}",
        frontend.file_name().unwrap().to_string_lossy()
    );
    bound.scanner.set_snapshot(ScanSnapshot {
        items: vec![scanned(
            StorageItemKind::Worktree,
            &rel,
            frontend.clone(),
            8,
        )],
        volume_free_bytes: 0,
        volume_total_bytes: 0,
    });
    let report = bound.storage.scan_now(repos.project.id()).await.unwrap();
    let item = report
        .items
        .iter()
        .find(|item| item.rel_path == rel)
        .expect("worktree");
    assert!(matches!(
        item.class,
        StorageClass::Keep {
            reason: KeepReason::AgentAttached
        }
    ));
}
