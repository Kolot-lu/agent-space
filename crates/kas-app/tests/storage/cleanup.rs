//! Cleanup actor rules and the automatic removal job.

use super::fx::{Fx, fx};
use kas_app::testing::{sample_model, scanned};
use kas_app::{Clock, StorageMarks};
use kas_domain::{
    Actor, Agent, AgentId, AgentKind, AgentName, AgentWorkspace, CleanupRequest, KeepReason,
    PermissionMode, RoleName, StorageClass, StorageItemKind,
};
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

fn worktree_node(rel: &str, path: PathBuf, dirty: bool) -> kas_app::ScannedNode {
    let mut node = scanned(StorageItemKind::Worktree, rel, path, 8);
    node.dirty = dirty;
    node
}

async fn dirty_worker(fx: &Fx) -> PathBuf {
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let path = zone.join("worktrees").join("worker").join("repo");
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[tokio::test]
async fn agent_removes_free_and_asks_approval_for_keep() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let free_path = zone.join("scratch");
    std::fs::create_dir_all(&free_path).unwrap();
    let keep_path = dirty_worker(&fx).await;
    let mut keep = worktree_node("worktrees/worker/repo", keep_path, true);
    keep.bytes = 20;
    fx.plant(vec![
        scanned(StorageItemKind::Other, "scratch", free_path, 10),
        keep,
    ]);
    fx.scan().await;
    let free_id = fx.item_id("scratch").await;
    let keep_id = fx.item_id("worktrees/worker/repo").await;
    let agent = AgentId::from_uuid(Uuid::from_u128(7));
    let outcome = fx
        .storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::Item(free_id),
            Actor::Agent(agent),
            false,
        )
        .await
        .unwrap();
    assert_eq!(outcome.removed, vec![free_id]);
    let asked = fx
        .storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::Item(keep_id),
            Actor::Agent(agent),
            false,
        )
        .await
        .unwrap();
    assert_eq!(asked.needs_approval, vec![keep_id]);
    let marks = fx.marks.get_all(fx.project.id()).await.unwrap();
    assert!(marks.iter().any(|mark| {
        mark.rel_path == "worktrees/worker/repo" && mark.approval_requested_by == Some(agent)
    }));
    let report = fx.storage.report(fx.project.id()).await.unwrap();
    let keep_item = report
        .items
        .iter()
        .find(|item| item.rel_path == "worktrees/worker/repo")
        .unwrap();
    assert_eq!(keep_item.approval_requested_by, Some(agent));
    fx.storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::Item(keep_id),
            Actor::User,
            true,
        )
        .await
        .unwrap();
    fx.plant(Vec::new());
    fx.scan().await;
    let after = fx.storage.report(fx.project.id()).await.unwrap();
    assert!(
        after
            .items
            .iter()
            .all(|item| item.rel_path != "worktrees/worker/repo")
    );
}

#[tokio::test]
async fn user_needs_confirmation_to_remove_a_dirty_worktree() {
    let fx = fx().await;
    let keep_path = dirty_worker(&fx).await;
    fx.plant(vec![worktree_node(
        "worktrees/worker/repo",
        keep_path,
        true,
    )]);
    fx.scan().await;
    let id = fx.item_id("worktrees/worker/repo").await;
    let err = fx
        .storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::Item(id),
            Actor::User,
            false,
        )
        .await
        .unwrap_err();
    assert!(err.to_string().contains("confirmation"));
}

#[tokio::test]
async fn auto_job_keeps_23h_and_removes_25h_but_never_dirty() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let clean = zone.join("worktrees").join("idle").join("repo");
    let dirty = zone.join("worktrees").join("busy").join("repo");
    std::fs::create_dir_all(&clean).unwrap();
    std::fs::create_dir_all(&dirty).unwrap();
    fx.plant(vec![
        worktree_node("worktrees/idle/repo", clean.clone(), false),
        worktree_node("worktrees/busy/repo", dirty, true),
    ]);
    fx.scan().await;
    let report = fx.storage.report(fx.project.id()).await.unwrap();
    assert!(report.items.iter().any(|item| {
        item.rel_path == "worktrees/idle/repo" && matches!(item.class, StorageClass::Auto { .. })
    }));
    assert!(report.items.iter().any(|item| {
        item.rel_path == "worktrees/busy/repo"
            && matches!(
                item.class,
                StorageClass::Keep {
                    reason: KeepReason::Uncommitted
                }
            )
    }));
    fx.clock.advance(Duration::from_hours(23));
    fx.storage.auto_cleanup(fx.project.id()).await.unwrap();
    assert_eq!(fx.workspace.removed().len(), 0);
    fx.clock.advance(Duration::from_hours(2));
    fx.storage.auto_cleanup(fx.project.id()).await.unwrap();
    assert_eq!(fx.workspace.removed(), vec![clean]);
}

#[tokio::test]
async fn auto_timer_is_stored_and_reset_when_class_leaves_auto() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let path = zone.join("worktrees").join("idle").join("repo");
    std::fs::create_dir_all(&path).unwrap();
    let clean = worktree_node("worktrees/idle/repo", path, false);
    fx.plant(vec![clean.clone()]);
    fx.scan().await;
    let first = fx.marks.get_all(fx.project.id()).await.unwrap();
    assert_eq!(first[0].auto_since, Some(fx.clock.now()));
    let stored = first[0].auto_since;
    fx.clock.advance(Duration::from_hours(3));
    fx.scan().await;
    let kept = fx.marks.get_all(fx.project.id()).await.unwrap();
    assert_eq!(kept[0].auto_since, stored);

    let mut dirty = clean;
    dirty.dirty = true;
    fx.plant(vec![dirty]);
    fx.scan().await;
    let reset = fx.marks.get_all(fx.project.id()).await.unwrap();
    assert_eq!(reset[0].auto_since, None);
}

#[tokio::test]
async fn all_free_and_auto_removes_worktree_once_with_cache_child() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let worktree = zone.join("worktrees").join("idle").join("repo");
    let cache = worktree.join("target");
    std::fs::create_dir_all(&cache).unwrap();
    let mut node = worktree_node("worktrees/idle/repo", worktree.clone(), false);
    node.children = vec![scanned(
        StorageItemKind::Cache,
        "worktrees/idle/repo/target",
        cache,
        4,
    )];
    fx.plant(vec![node]);
    fx.scan().await;
    let worktree_id = fx.item_id("worktrees/idle/repo").await;
    let outcome = fx
        .storage
        .cleanup(
            fx.project.id(),
            CleanupRequest::AllFreeAndAuto,
            Actor::User,
            true,
        )
        .await
        .unwrap();
    assert_eq!(outcome.removed, vec![worktree_id]);
    assert_eq!(fx.workspace.removed(), vec![worktree]);
    assert_eq!(fx.scanner.removed().len(), 0);
}

#[tokio::test]
async fn a_cache_git_no_longer_calls_build_output_is_not_deleted() {
    let fx = fx().await;
    let zone = fx.storage.zone_root(&fx.project).await.unwrap();
    let worktree = zone.join("worktrees").join("idle").join("repo");
    let cache = worktree.join("src").join("dist");
    std::fs::create_dir_all(&cache).unwrap();
    let mut node = worktree_node("worktrees/idle/repo", worktree, false);
    let rel = "worktrees/idle/repo/src/dist";
    node.children = vec![scanned(StorageItemKind::Cache, rel, cache.clone(), 4)];
    fx.plant(vec![node]);
    fx.scan().await;
    let report = fx.storage.report(fx.project.id()).await.unwrap();
    let id = report.items[0].children[0].id;
    fx.scanner.refuse_build_output(cache);

    let refused = fx
        .storage
        .cleanup(fx.project.id(), CleanupRequest::Item(id), Actor::User, true)
        .await;

    let message = refused.expect_err("refused").to_string();
    assert!(message.contains("was not deleted"), "{message}");
    assert_eq!(fx.scanner.removed().len(), 0);
}

#[tokio::test]
async fn checkout_of_a_removed_agent_is_left_behind_and_still_named_after_it() {
    let fx = fx().await;
    let path = dirty_worker(&fx).await;
    let id = AgentId::from_uuid(Uuid::from_u128(11));
    let mut worker = Agent::new(
        id,
        fx.project.id(),
        AgentName::new("worker").unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        sample_model(),
        PermissionMode::Manual,
    );
    worker.set_workspace(AgentWorkspace::Worktree {
        cwd: path.clone(),
        repo: fx.project.repos()[0].id(),
        others: Vec::new(),
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&worker).await.unwrap();
    let (agents, _) = kas_app::build_agent_graph(fx.deps.clone());
    let removal = agents
        .remove(kas_app::ProjectScope::Owner, worker.id(), true)
        .await
        .unwrap();
    assert!(removal.removed);

    fx.plant(vec![worktree_node(
        "worktrees/worker/repo",
        path.clone(),
        true,
    )]);
    fx.scan().await;

    let report = fx.storage.report(fx.project.id()).await.unwrap();
    let item = &report.items[0];
    assert_eq!(item.agent, Some(worker.id()));
    assert!(
        matches!(
            item.class,
            StorageClass::Keep {
                reason: KeepReason::Uncommitted
            }
        ),
        "{:?}",
        item.class
    );
    assert!(path.exists());
}
