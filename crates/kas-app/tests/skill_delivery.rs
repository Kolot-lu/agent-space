//! Launch skill delivery and pack listing on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "skill_delivery_fx.rs"]
mod skill_delivery_fx;

use kas_app::ProjectScope;
use kas_app::ports::EnvDenyStyle;
use kas_domain::{
    AgentKind, AgentName, PackSectionKind, PermissionMode, RoleFilter, RoleName, SkillName,
};
use skill_delivery_fx::{add_skill, inplace_fx, role_only, spawn_worker, worktree_fx};

async fn worktree_worker_with_nsh() -> (skill_delivery_fx::Fx, kas_domain::Agent) {
    let fx = worktree_fx(true).await;
    add_skill(&fx, "nsh", "Build nsh apps", RoleFilter::All).await;
    let agent = spawn_worker(&fx).await;
    (fx, agent)
}

#[tokio::test]
async fn worktree_launch_copies_role_skill() {
    let (_fx, agent) = worktree_worker_with_nsh().await;
    let dest = agent
        .workspace()
        .expect("cwd")
        .cwd()
        .join(".claude/skills/nsh/SKILL.md");
    assert!(dest.is_file(), "{}", dest.display());
}

#[tokio::test]
async fn in_place_or_missing_dir_skips_copy_and_lists_pack() {
    let fx = inplace_fx(false).await;
    add_skill(&fx, "nsh", "Build nsh apps", RoleFilter::All).await;
    let agent = spawn_worker(&fx).await;
    let cwd = agent.workspace().expect("cwd").cwd();
    assert!(!cwd.join(".claude/skills/nsh").exists());
    let pack = task_pack(&fx).await;
    let skills = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Skills)
        .expect("skills");
    assert!(
        skills
            .items
            .iter()
            .any(|item| item.text.contains("nsh — Build nsh apps")),
        "{:?}",
        skills.items
    );
    assert!(
        skills
            .items
            .iter()
            .any(|item| item.text.contains("get_skill")),
        "{:?}",
        skills.items
    );
}

#[tokio::test]
async fn empty_skill_list_omits_pack_section() {
    let fx = inplace_fx(false).await;
    let pack = task_pack(&fx).await;
    assert!(
        pack.sections
            .iter()
            .all(|section| section.kind != PackSectionKind::Skills)
    );
}

async fn task_pack(fx: &skill_delivery_fx::Fx) -> kas_domain::ContextPack {
    let task = kas_app::testing::create_titled_task(&fx.tasks, fx.project.id(), "Ship").await;
    fx.context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack")
}

#[tokio::test]
async fn materialize_failure_does_not_block_spawn() {
    let fx = worktree_fx(true).await;
    add_skill(&fx, "nsh", "Build nsh apps", RoleFilter::All).await;
    fx.skill_files.fail_materialize();
    let agent = spawn_worker(&fx).await;
    assert_eq!(agent.status(), &kas_domain::AgentStatus::Idle);
    let dest = agent
        .workspace()
        .expect("cwd")
        .cwd()
        .join(".claude/skills/nsh");
    assert!(!dest.exists());
}

#[tokio::test]
async fn coordinator_gets_role_skills_only() {
    let fx = worktree_fx(true).await;
    add_skill(&fx, "lead-notes", "Lead notes", role_only("lead")).await;
    add_skill(&fx, "core-notes", "Core notes", role_only("core")).await;
    let agent = fx
        .agents
        .spawn(
            fx.project.id(),
            AgentName::new("coord").unwrap(),
            RoleName::new("lead").unwrap(),
            AgentKind::Coordinator,
            kas_app::testing::sample_model(),
            PermissionMode::Auto,
        )
        .await
        .expect("coord");
    let cwd = agent.workspace().expect("cwd").cwd();
    assert!(cwd.join(".claude/skills/lead-notes/SKILL.md").is_file());
    assert!(!cwd.join(".claude/skills/core-notes").exists());
}

#[tokio::test]
async fn attached_skill_copies_when_task_starts() {
    let fx = worktree_fx(true).await;
    add_skill(&fx, "docs", "Docs notes", role_only("qa")).await;
    let agent = spawn_worker(&fx).await;
    let cwd = agent.workspace().expect("cwd").cwd().to_path_buf();
    assert!(!cwd.join(".claude/skills/docs").exists());
    let task = kas_app::testing::create_titled_task(&fx.tasks, fx.project.id(), "Ship").await;
    fx.tooling
        .attach_skill(
            ProjectScope::Owner,
            task.id(),
            &SkillName::new("docs").unwrap(),
        )
        .await
        .expect("attach");
    kas_app::testing::assign_and_start(&fx.tasks, task, agent.id()).await;
    assert!(cwd.join(".claude/skills/docs/SKILL.md").is_file());
}

#[tokio::test]
async fn relaunch_prunes_removed_skill_on_same_worktree() {
    let (fx, agent) = worktree_worker_with_nsh().await;
    let cwd = agent.workspace().expect("cwd").cwd().to_path_buf();
    assert!(cwd.join(".claude/skills/nsh/SKILL.md").is_file());
    fx.agents
        .stop(ProjectScope::Owner, agent.id())
        .await
        .expect("stop");
    fx.tooling
        .remove_skill(
            ProjectScope::Owner,
            fx.project.id(),
            &SkillName::new("nsh").unwrap(),
            false,
        )
        .await
        .expect("remove");
    fx.agents.restart(agent.id()).await.expect("restart");
    assert!(!cwd.join(".claude/skills/nsh").exists());
}

#[tokio::test]
async fn worktree_cursor_provider_gets_deny_file_for_user_checkouts() {
    let fx = worktree_fx(false).await;
    fx.connector
        .with_env_deny(sample_provider(), Some(EnvDenyStyle::CursorCliConfig));
    let agent = spawn_worker(&fx).await;
    let cwd = agent.workspace().expect("cwd").cwd().to_path_buf();
    let calls = fx.guard.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, cwd);
    assert_eq!(calls[0].1, EnvDenyStyle::CursorCliConfig);
    assert_eq!(calls[0].2[0], fx.project.root());
    assert!(!calls[0].2.contains(&cwd));
}

#[tokio::test]
async fn every_launch_names_the_user_checkouts() {
    for fx in [worktree_fx(false).await, inplace_fx(false).await] {
        spawn_worker(&fx).await;
        let launch = fx.connector.launches().pop().expect("launch");
        assert_eq!(launch.protected_env_roots[0], fx.project.root());
    }
}

#[tokio::test]
async fn session_settings_style_writes_no_worktree_file() {
    let fx = worktree_fx(false).await;
    fx.connector
        .with_env_deny(sample_provider(), Some(EnvDenyStyle::ClaudeSessionSettings));
    spawn_worker(&fx).await;
    assert_eq!(fx.guard.calls(), []);
}

#[tokio::test]
async fn in_place_agent_does_not_apply_env_guard() {
    let fx = inplace_fx(false).await;
    fx.connector
        .with_env_deny(sample_provider(), Some(EnvDenyStyle::CursorCliConfig));
    spawn_worker(&fx).await;
    assert_eq!(fx.guard.calls(), []);
}

#[tokio::test]
async fn provider_without_env_deny_does_not_apply() {
    let fx = worktree_fx(false).await;
    spawn_worker(&fx).await;
    assert_eq!(fx.guard.calls(), []);
}

#[tokio::test]
async fn apply_error_does_not_fail_launch() {
    let fx = worktree_fx(false).await;
    fx.connector
        .with_env_deny(sample_provider(), Some(EnvDenyStyle::CursorCliConfig));
    fx.guard.fail_apply();
    let agent = spawn_worker(&fx).await;
    assert_eq!(agent.status(), &kas_domain::AgentStatus::Idle);
    assert_eq!(fx.guard.calls().len(), 1);
}

fn sample_provider() -> kas_domain::ProviderId {
    kas_app::testing::sample_model().provider
}
