//! Daemon E2E: skill copies, pack listing, `get_skill` and coordinator attach.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod boot;
mod git;

use boot::{
    add_skill, assign_and_start, boot, create_and_assign, create_task, live_pack, remove_skill,
    set_worktrees, spawn_worker, worker_token, workspace_cwd,
};
use git::{exclude_count, exclude_path};
use serde_json::json;

#[tokio::test]
async fn fake_with_skills_dir_copies_on_worktree_launch() {
    let mut boot = boot(true).await;
    add_skill(&mut boot, "nsh", &["core"]).await;
    set_worktrees(&mut boot).await;
    let worker = spawn_worker(&mut boot, "core").await;
    let cwd = workspace_cwd(&worker);
    assert!(cwd.join(".claude/skills/nsh/SKILL.md").is_file());
    let exclude = exclude_path(&cwd);
    assert_eq!(exclude_count(&exclude, ".claude/skills/nsh"), 1);
    let task = create_and_assign(&mut boot, &worker).await;
    assign_and_start(&mut boot, &task, &worker).await;
    assert!(cwd.join(".claude/skills/nsh/SKILL.md").is_file());
    assert_eq!(exclude_count(&exclude, ".claude/skills/nsh"), 1);
    remove_skill(&mut boot, "nsh").await;
    let next = create_task(&mut boot).await;
    assign_and_start(&mut boot, &next, &worker).await;
    assert!(!cwd.join(".claude/skills/nsh").exists());
}

#[tokio::test]
async fn fake_without_skills_dir_lists_pack_and_get_skill() {
    let mut boot = boot(false).await;
    add_skill(&mut boot, "nsh", &["core"]).await;
    add_skill(&mut boot, "qa-only", &["qa"]).await;
    let worker = spawn_worker(&mut boot, "core").await;
    assert!(!workspace_cwd(&worker).join(".claude/skills").exists());
    let task = create_and_assign(&mut boot, &worker).await;
    let pack = live_pack(&mut boot, &task).await;
    assert!(pack.contains("nsh — Build nsh apps"), "{pack}");
    assert!(pack.contains("get_skill"), "{pack}");
    let token = worker_token(&mut boot, &worker).await;
    let body = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &token,
        "get_skill",
        &json!({ "name": "nsh" }),
    )
    .await;
    assert!(body.contains("# nsh"), "{body}");
    let (_status, missing) = crate::common::call_tool(
        boot.relay.mcp_router.clone(),
        &token,
        "get_skill",
        &json!({ "name": "nope" }),
    )
    .await;
    let text = crate::common::tool_text(&missing);
    assert!(text.to_lowercase().contains("not found"), "{text}");
    let (_status, unassigned) = crate::common::call_tool(
        boot.relay.mcp_router.clone(),
        &token,
        "get_skill",
        &json!({ "name": "qa-only" }),
    )
    .await;
    let unassigned_text = crate::common::tool_text(&unassigned);
    assert!(
        unassigned_text.to_lowercase().contains("not found"),
        "{unassigned_text}"
    );
}

#[tokio::test]
async fn coordinator_attach_skill_reaches_next_worker_launch() {
    let mut boot = boot(true).await;
    add_skill(&mut boot, "docs", &["qa"]).await;
    set_worktrees(&mut boot).await;
    let first = spawn_worker(&mut boot, "core").await;
    assert!(!workspace_cwd(&first).join(".claude/skills/docs").exists());
    let task = create_task(&mut boot).await;
    let attached = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "attach_skill",
        &json!({ "task": task, "skill": "docs" }),
    )
    .await;
    assert!(attached.contains("applied"), "{attached}");
    assign_and_start(&mut boot, &task, &first).await;
    assert!(
        workspace_cwd(&first)
            .join(".claude/skills/docs/SKILL.md")
            .is_file()
    );
}
