use super::*;
use std::path::PathBuf;

#[tokio::test]
async fn prune_rules() {
    let fx = fixture().await;
    let worker = seed_worker(&fx, "w", true).await;
    let missing = "11111111-1111-1111-1111-111111111111";
    let old_done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "Old").await, worker.id()).await,
    )
    .await;
    let recent_done = finish(
        &fx,
        assign_start(&fx, new_task(&fx, "Recent").await, worker.id()).await,
    )
    .await;
    let open = new_task(&fx, "Open").await;
    let now = fx.clock.now().unix_timestamp();
    fx.workspace.push_checkpoint_tasks(Ok(vec![
        (missing.into(), now - Duration::days(20).whole_seconds()),
        (
            old_done.id().to_string(),
            now - Duration::days(20).whole_seconds(),
        ),
        (
            recent_done.id().to_string(),
            now - Duration::days(2).whole_seconds(),
        ),
        (
            open.id().to_string(),
            now - Duration::days(20).whole_seconds(),
        ),
    ]));
    fx.workspace.push_delete_checkpoints(Ok(2));
    fx.workspace.push_delete_checkpoints(Ok(3));
    assert_eq!(fx.checkpoints.prune().await.unwrap(), 5);
}

#[tokio::test]
async fn prune_continues_after_failing_repo() {
    let fx = fixture().await;
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let mut repos = project.repos().to_vec();
    let broken = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(99)),
        fx.project,
        RepoName::new("broken").expect("name"),
        PathBuf::from("/kas-broken-repo"),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    repos.insert(0, broken);
    project.set_repos(repos).expect("set");
    fx.deps.projects.save(&project).await.expect("save");
    let missing = "22222222-2222-2222-2222-222222222222";
    fx.workspace
        .push_checkpoint_tasks(Err(AppError::Runtime("broken repo".into())));
    fx.workspace
        .push_checkpoint_tasks(Ok(vec![(missing.into(), 1)]));
    fx.workspace.push_delete_checkpoints(Ok(4));
    assert_eq!(fx.checkpoints.prune().await.unwrap(), 4);
}
