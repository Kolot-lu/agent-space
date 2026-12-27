//! Compose helpers for the skills daemon E2E.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{
    AgentKind, ChangeKindDto, Command, CommandOutput, IsolationMode, ProjectId, RoleFilterDto,
    SkillInputDto, SkillSourceDto,
};
use serde_json::json;
use std::path::PathBuf;

const UI_TOKEN: &str = "ui-token";

pub(super) struct Boot {
    pub(super) _data: tempfile::TempDir,
    pub(super) _git: tempfile::TempDir,
    pub(super) relay: crate::common::RelayServer,
    pub(super) ui: crate::common::SeenUi,
    pub(super) project: ProjectId,
    pub(super) token: String,
    pub(super) skill_src: tempfile::TempDir,
    pub(super) req: u32,
}

pub(super) async fn boot(skills_dir: bool) -> Boot {
    let data = tempfile::tempdir().expect("data");
    let git = crate::common::make_git_dir();
    let skill_src = tempfile::tempdir().expect("skills");
    let script = data.path().join("script.json");
    crate::common::write_coordinator_mcp_script(&script, "skills-e2e");
    let mut options = crate::common::compose_options_with_script(
        data.path().to_path_buf(),
        UI_TOKEN,
        Some(script),
    );
    options.fake_skills_dir = skills_dir;
    let relay = crate::common::start_relay_with(options).await;
    let mut ui = crate::common::SeenUi::connect(relay.addr, UI_TOKEN).await;
    let (project, token) = ui
        .open_demo_project(&git.path().to_string_lossy(), "skills-e2e")
        .await;
    Boot {
        _data: data,
        _git: git,
        relay,
        ui,
        project,
        token,
        skill_src,
        req: 3,
    }
}

pub(super) async fn add_skill(boot: &mut Boot, name: &str, roles: &[&str]) {
    let dir = kas_app::testing::write_skill_folder(boot.skill_src.path(), name, "Build nsh apps");
    propose(
        boot,
        format!("add {name}"),
        ChangeKindDto::AddSkill {
            input: SkillInputDto {
                name: name.into(),
                source: SkillSourceDto::Folder {
                    path: dir.to_string_lossy().into_owned(),
                },
                roles: RoleFilterDto::Roles {
                    roles: roles.iter().map(|role| (*role).to_owned()).collect(),
                },
            },
        },
    )
    .await;
}

pub(super) async fn remove_skill(boot: &mut Boot, name: &str) {
    propose(
        boot,
        format!("remove {name}"),
        ChangeKindDto::RemoveSkill { name: name.into() },
    )
    .await;
}

async fn propose(boot: &mut Boot, reason: String, item: ChangeKindDto) {
    let id = next_req(boot);
    match boot
        .ui
        .request(
            id,
            Command::ProposeChanges {
                project: boot.project.clone(),
                reason,
                items: vec![item],
            },
        )
        .await
    {
        CommandOutput::Changeset { .. } => {}
        other => panic!("expected Changeset, got {other:?}"),
    }
}

fn next_req(boot: &mut Boot) -> u32 {
    let id = boot.req;
    boot.req += 1;
    id
}

pub(super) async fn set_worktrees(boot: &mut Boot) {
    let id = next_req(boot);
    match boot
        .ui
        .request(
            id,
            Command::SetProjectIsolation {
                id: boot.project.clone(),
                isolation: IsolationMode::Worktrees,
            },
        )
        .await
    {
        CommandOutput::Project { .. } => {}
        other => panic!("expected Project, got {other:?}"),
    }
}

pub(super) async fn spawn_worker(boot: &mut Boot, name: &str) -> kas_protocol::Agent {
    spawn_named(boot, name).await
}

pub(super) async fn assign_and_start(boot: &mut Boot, task: &str, worker: &kas_protocol::Agent) {
    assign(boot, task, worker).await;
    let _ = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "update_task",
        &json!({ "task": task, "command": "start" }),
    )
    .await;
}

async fn spawn_named(boot: &mut Boot, name: &str) -> kas_protocol::Agent {
    let id = next_req(boot);
    let agent = crate::common::relay_agent(name, AgentKind::Worker);
    match boot
        .ui
        .request(
            id,
            Command::SpawnAgent {
                project: boot.project.clone(),
                agent,
            },
        )
        .await
    {
        CommandOutput::Agent { agent } => agent,
        other => panic!("expected Agent, got {other:?}"),
    }
}

pub(super) async fn create_task(boot: &mut Boot) -> String {
    let created = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "create_task",
        &json!({ "title": "Ship", "role": "core" }),
    )
    .await;
    crate::common::field_after(&created, "id")
}

pub(super) async fn create_and_assign(boot: &mut Boot, worker: &kas_protocol::Agent) -> String {
    let task = create_task(boot).await;
    assign(boot, &task, worker).await;
    task
}

async fn assign(boot: &Boot, task: &str, worker: &kas_protocol::Agent) {
    let _ = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "assign_task",
        &json!({ "task": task, "agent": worker.id.to_string() }),
    )
    .await;
}

pub(super) async fn live_pack(boot: &mut Boot, task: &str) -> String {
    let id = next_req(boot);
    match boot
        .ui
        .request(
            id,
            Command::GetTaskContext {
                project_id: boot.project.clone(),
                task_id: kas_protocol::TaskId::new(task),
                live: true,
            },
        )
        .await
    {
        CommandOutput::TaskContext {
            context: Some(view),
        } => view
            .sections
            .iter()
            .flat_map(|section| section.items.iter().map(|item| item.text.clone()))
            .collect::<Vec<_>>()
            .join("\n"),
        other => panic!("expected TaskContext, got {other:?}"),
    }
}

pub(super) async fn worker_token(boot: &mut Boot, worker: &kas_protocol::Agent) -> String {
    let request = next_req(boot);
    crate::common::echo_mcp_token(
        &mut boot.ui.ws,
        kas_protocol::RequestId(request),
        &worker.id,
        &mut boot.ui.backlog,
    )
    .await
}

pub(super) fn workspace_cwd(agent: &kas_protocol::Agent) -> PathBuf {
    match agent.workspace.as_ref().expect("workspace") {
        kas_protocol::AgentWorkspace::InPlace { cwd }
        | kas_protocol::AgentWorkspace::Worktree { cwd, .. }
        | kas_protocol::AgentWorkspace::ReadOnly { cwd, .. } => PathBuf::from(cwd),
    }
}
