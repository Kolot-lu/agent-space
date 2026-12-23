//! Shared checkpoint numbers across checkouts.

use super::*;
use kas_domain::{Repo, RepoCheckout, RepoName};

fn rid(n: u128) -> RepoId {
    RepoId::from_uuid(Uuid::from_u128(n))
}

async fn multi_worker(fx: &Fixture) -> Agent {
    let mut project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let primary = project.repos().first().map_or(rid(1), Repo::id);
    let web_path = project.root().join("web");
    let _ = std::fs::create_dir_all(&web_path);
    let second = rid(9);
    let mut repos = project.repos().to_vec();
    repos.push(
        Repo::new(
            second,
            fx.project,
            RepoName::new("web").expect("n"),
            web_path,
            "main".into(),
            None,
            Vec::new(),
        )
        .expect("repo"),
    );
    project.set_repos(repos).expect("set");
    fx.deps.projects.save(&project).await.expect("save");
    let mut agent = Agent::new(
        AgentId::from_uuid(fx.deps.ids.next_uuid()),
        fx.project,
        AgentName::new("multi").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    );
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: PathBuf::from("/wt/app"),
        repo: primary,
        others: vec![RepoCheckout {
            repo: second,
            path: PathBuf::from("/wt/web"),
        }],
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&agent).await.expect("save");
    agent
}

fn listed(number: u32, label: &str) -> CheckpointList {
    CheckpointList {
        items: vec![cp(number, label, i64::from(number))],
        current: None,
    }
}

async fn started(fx: &Fixture) -> Task {
    let worker = multi_worker(fx).await;
    assign_start(fx, new_task(fx, "T").await, worker.id()).await
}

#[tokio::test]
async fn create_uses_same_number_on_both_checkouts() {
    let fx = fixture().await;
    let task = started(&fx).await;
    let before = fx.workspace.create_checkpoint_calls().len();
    for _ in 0..2 {
        fx.workspace.push_checkpoint_list(Ok(listed(1, "auto")));
    }
    for _ in 0..2 {
        fx.workspace.push_checkpoint(Ok(cp(2, "snap", 2)));
    }
    let created = fx
        .checkpoints
        .create(ProjectScope::Owner, task.id(), "snap".into())
        .await
        .expect("create");
    assert_eq!(created.number, 2);
    let added = &fx.workspace.create_checkpoint_calls()[before..];
    assert_eq!(added.len(), 2);
    assert_eq!(added[0].3, Some(2));
    assert_eq!(added[1].3, Some(2));
    assert_eq!(added[0].0, PathBuf::from("/wt/app"));
    assert_eq!(added[1].0, PathBuf::from("/wt/web"));
}

#[tokio::test]
async fn list_returns_one_entry_per_checkout() {
    let fx = fixture().await;
    let task = started(&fx).await;
    fx.workspace.push_checkpoint_list(Ok(CheckpointList {
        items: vec![cp(1, "a", 1)],
        current: Some(1),
    }));
    fx.workspace.push_checkpoint_list(Ok(listed(1, "a")));
    let listed_out = fx
        .checkpoints
        .list(ProjectScope::Owner, task.id())
        .await
        .expect("list");
    let CheckpointTarget::Worktrees { repos } = listed_out.target else {
        panic!("expected worktrees");
    };
    assert_eq!(repos.len(), 2);
    assert_eq!(repos[0].list.items[0].number, 1);
    assert_eq!(repos[1].list.items[0].number, 1);
}

#[tokio::test]
async fn diff_qualifies_paths_with_two_checkouts() {
    let fx = fixture().await;
    let task = started(&fx).await;
    for _ in 0..2 {
        fx.workspace.push_checkpoint_list(Ok(listed(1, "a")));
    }
    fx.workspace
        .push_checkpoint_diff(Ok(vec![kas_app::FileChange {
            path: "a.rs".into(),
            added: 1,
            removed: 0,
            binary: false,
        }]));
    fx.workspace
        .push_checkpoint_diff(Ok(vec![kas_app::FileChange {
            path: "b.ts".into(),
            added: 2,
            removed: 0,
            binary: false,
        }]));
    let files = fx
        .checkpoints
        .diff(ProjectScope::Owner, task.id(), 1)
        .await
        .expect("diff");
    assert_eq!(files.len(), 2);
    assert!(files.iter().all(|f| f.path.contains(':')));
}

#[tokio::test]
async fn rollback_restores_holders_and_names_untouched() {
    let fx = fixture().await;
    let task = started(&fx).await;
    let with = listed(1, "old");
    let bare = CheckpointList {
        items: Vec::new(),
        current: None,
    };
    for list in [with.clone(), with.clone(), bare.clone(), with, bare] {
        fx.workspace.push_checkpoint_list(Ok(list));
    }
    let backup = cp(2, "Backup before rolling back to “old”", 2);
    fx.workspace.push_checkpoint(Ok(backup.clone()));
    fx.workspace.push_checkpoint(Ok(backup));
    fx.workspace.push_restore(Ok(()));
    let outcome = fx
        .checkpoints
        .rollback(ProjectScope::Owner, task.id(), 1)
        .await
        .expect("rollback");
    assert_eq!(outcome.backup.number, 2);
    assert_eq!(outcome.untouched, vec!["web".to_owned()]);
    assert_eq!(fx.workspace.restore_checkpoint_calls().len(), 1);
}
