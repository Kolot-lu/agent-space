//! Coordinator tools must hide another project's ids as not found.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{create_other_project, fixture};
use super::common::http::call_coord_tool;
use super::common::permissions::save_pending_allow;
use kas_app::testing::sample_worker;
use kas_domain::{AgentId, PermissionStatus, RoleName, TaskSpec, TaskTitle};

const MISSING_AGENT: &str = "00000000-0000-0000-0000-000000000099";
const MISSING_TASK: &str = "00000000-0000-0000-0000-000000000098";
const MISSING_PERM: &str = "00000000-0000-0000-0000-000000000097";

async fn spawn_foreign_worker(
    fx: &super::common::fixture::Fixture,
    project: kas_domain::ProjectId,
) -> AgentId {
    let id = AgentId::from_uuid(fx.app.deps().ids.next_uuid());
    fx.app
        .deps()
        .agents
        .save(&sample_worker(id, project, "outsider"))
        .await
        .expect("foreign worker");
    id
}

fn assert_hidden(foreign: &str, missing: &str, foreign_id: &str, missing_id: &str) {
    assert!(foreign.contains("not found"), "{foreign}");
    assert_eq!(
        foreign.replace(foreign_id, "id"),
        missing.replace(missing_id, "id"),
    );
}

async fn hide_named(
    fx: &super::common::fixture::Fixture,
    tool: &str,
    foreign_args: &str,
    missing_args: &str,
    foreign_id: &str,
    missing_id: &str,
) {
    let hidden = call_coord_tool(fx, tool, foreign_args).await;
    let missing = call_coord_tool(fx, tool, missing_args).await;
    assert_hidden(&hidden, &missing, foreign_id, missing_id);
}

async fn hide_agent_tool(fx: &super::common::fixture::Fixture, tool: &str, foreign_id: &str) {
    hide_named(
        fx,
        tool,
        &format!(r#"{{"agent":"{foreign_id}"}}"#),
        &format!(r#"{{"agent":"{MISSING_AGENT}"}}"#),
        foreign_id,
        MISSING_AGENT,
    )
    .await;
}

#[tokio::test]
async fn coordinator_cannot_control_or_message_foreign_agent() {
    let fx = fixture("kas-mcp-scope-agent").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign = spawn_foreign_worker(&fx, other.id()).await;
    let before = fx
        .app
        .deps()
        .agents
        .get(foreign)
        .await
        .expect("get")
        .expect("row");
    let foreign_id = foreign.to_string();

    hide_agent_tool(&fx, "pause_agent", &foreign_id).await;
    hide_agent_tool(&fx, "resume_agent", &foreign_id).await;
    hide_agent_tool(&fx, "stop_agent", &foreign_id).await;
    hide_named(
        &fx,
        "send_input",
        &format!(r#"{{"agent":"{foreign_id}","text":"hi"}}"#),
        &format!(r#"{{"agent":"{MISSING_AGENT}","text":"hi"}}"#),
        &foreign_id,
        MISSING_AGENT,
    )
    .await;
    hide_named(
        &fx,
        "send_message",
        &format!(r#"{{"to":"{foreign_id}","kind":"note","subject":"hi","body":"hello"}}"#),
        &format!(r#"{{"to":"{MISSING_AGENT}","kind":"note","subject":"hi","body":"hello"}}"#),
        &foreign_id,
        MISSING_AGENT,
    )
    .await;

    let after = fx
        .app
        .deps()
        .agents
        .get(foreign)
        .await
        .expect("get")
        .expect("row");
    assert_eq!(after.status(), before.status());
    assert_eq!(
        fx.app.mailbox().inbox(foreign, false).await.expect("inbox"),
        Vec::<kas_domain::Message>::new()
    );
}

async fn create_task(
    fx: &super::common::fixture::Fixture,
    project: kas_domain::ProjectId,
    title: &str,
) -> kas_domain::Task {
    fx.app
        .tasks()
        .create(
            project,
            TaskTitle::new(title).unwrap(),
            TaskSpec::default(),
            RoleName::new("core").unwrap(),
        )
        .await
        .expect("task")
}

async fn unassigned(fx: &super::common::fixture::Fixture, id: kas_domain::TaskId) {
    let stored = fx
        .app
        .deps()
        .tasks
        .get(id)
        .await
        .expect("get")
        .expect("row");
    assert_eq!(stored.assignee(), None);
}

#[tokio::test]
async fn coordinator_cannot_assign_foreign_task() {
    let fx = fixture("kas-mcp-scope-task").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign_task = create_task(&fx, other.id(), "Other").await;
    let hidden = call_coord_tool(
        &fx,
        "assign_task",
        &format!(
            r#"{{"task":"{}","agent":"{}"}}"#,
            foreign_task.id(),
            fx.worker_id
        ),
    )
    .await;
    let missing = call_coord_tool(
        &fx,
        "assign_task",
        &format!(r#"{{"task":"{MISSING_TASK}","agent":"{}"}}"#, fx.worker_id),
    )
    .await;
    assert_hidden(
        &hidden,
        &missing,
        &foreign_task.id().to_string(),
        MISSING_TASK,
    );
    unassigned(&fx, foreign_task.id()).await;
}

#[tokio::test]
async fn coordinator_cannot_assign_foreign_assignee() {
    let fx = fixture("kas-mcp-scope-assignee").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign_agent = spawn_foreign_worker(&fx, other.id()).await;
    let own_task = create_task(&fx, fx.project_id, "Own").await;
    let hidden = call_coord_tool(
        &fx,
        "assign_task",
        &format!(
            r#"{{"task":"{}","agent":"{}"}}"#,
            own_task.id(),
            foreign_agent
        ),
    )
    .await;
    let missing = call_coord_tool(
        &fx,
        "assign_task",
        &format!(
            r#"{{"task":"{}","agent":"{MISSING_AGENT}"}}"#,
            own_task.id()
        ),
    )
    .await;
    assert_hidden(&hidden, &missing, &foreign_agent.to_string(), MISSING_AGENT);
    unassigned(&fx, own_task.id()).await;
}

#[tokio::test]
async fn coordinator_cannot_answer_foreign_permission() {
    let fx = fixture("kas-mcp-scope-perm").await;
    let (_git, other) = create_other_project(&fx).await;
    let foreign = spawn_foreign_worker(&fx, other.id()).await;
    let request_id = save_pending_allow(&fx, foreign).await;

    let hidden = call_coord_tool(
        &fx,
        "answer_permission",
        &format!(r#"{{"id":"{request_id}","choice":"allow"}}"#),
    )
    .await;
    let missing = call_coord_tool(
        &fx,
        "answer_permission",
        &format!(r#"{{"id":"{MISSING_PERM}","choice":"allow"}}"#),
    )
    .await;
    assert_hidden(&hidden, &missing, &request_id.to_string(), MISSING_PERM);
    let stored = fx
        .app
        .deps()
        .permissions
        .get(request_id)
        .await
        .expect("get")
        .expect("row");
    assert!(matches!(stored.status(), PermissionStatus::Pending));
}
