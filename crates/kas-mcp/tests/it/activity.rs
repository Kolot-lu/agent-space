//! Coordinator `get_agent_activity` and project-wide `kill_command`.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, create_other_project, fixture};
use crate::common::http::{call_coord_tool, call_worker_tool};
use kas_app::RunCommandRequest;
use kas_app::testing::{FakeProcessScript, force_waiting_limit, sample_model};
use kas_domain::{
    AgentCommand, AgentEventKind, AgentId, AgentKind, AgentName, CommandClass, LimitKind, Message,
    MessageId, MessageKind, NewReport, PermissionMode, PermissionOption, PermissionOptionKind,
    PermissionRequest, PermissionRequestId, Recipient, ReportOutcome, RoleName, Sender,
    ToolCallStatus, ToolKind, WaitMode,
};
use std::time::Duration;
use time::OffsetDateTime;

fn hang_script() -> FakeProcessScript {
    FakeProcessScript {
        lines: vec!["tick".into()],
        exit_code: 0,
        delay: Some(Duration::from_secs(45)),
        rss_bytes: Some(128),
        pid: Some(11),
    }
}

fn command_id(text: &str) -> String {
    text.split_whitespace()
        .find_map(|part| part.strip_prefix("id="))
        .expect("command id")
        .to_owned()
}

async fn activity_of(fx: &Fixture, agent: &str) -> String {
    call_coord_tool(
        fx,
        "get_agent_activity",
        &format!(r#"{{"agent":"{agent}"}}"#),
    )
    .await
}

async fn worker_sleep(fx: &Fixture) -> String {
    fx.command_runner.push_script(hang_script());
    let started = call_worker_tool(
        fx,
        "run_command",
        r#"{"argv":["sleep","45"],"class":"other","wait":"detached"}"#,
    )
    .await;
    command_id(&started)
}

async fn start_hang(
    fx: &Fixture,
    project: kas_domain::ProjectId,
    agent: Option<AgentId>,
) -> kas_domain::CommandId {
    fx.command_runner.push_script(hang_script());
    fx.commands
        .run(RunCommandRequest {
            project,
            agent,
            argv: vec!["sleep".into(), "45".into()],
            cwd: None,
            class: Some(CommandClass::Other),
            wait: WaitMode::Detached,
            env: Vec::new(),
        })
        .await
        .expect("hang run")
        .id()
}

async fn spawn_named(fx: &Fixture, project: kas_domain::ProjectId, name: &str) -> AgentId {
    fx.agents
        .spawn(
            project,
            AgentName::new(name).unwrap(),
            RoleName::new("edit").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::AcceptEdits,
        )
        .await
        .expect("spawn")
        .id()
}

#[tokio::test]
async fn activity_running_shows_tools_and_command() {
    let fx = fixture("kas-mcp-activity-run").await;
    fx.agents
        .send_input(fx.worker_id, "keep going".into())
        .await
        .expect("prompt");
    let now = fx.app.deps().clock.now();
    fx.app
        .deps()
        .event_log
        .append(
            fx.worker_id,
            now,
            AgentEventKind::ToolCall {
                call_id: "c1".into(),
                title: "Read src/lib.rs".into(),
                tool_kind: ToolKind::Read,
            },
        )
        .await
        .expect("tool call");
    fx.app
        .deps()
        .event_log
        .append(
            fx.worker_id,
            now,
            AgentEventKind::ToolResult {
                call_id: "c1".into(),
                status: ToolCallStatus::Completed,
                output: Some("ok".into()),
            },
        )
        .await
        .expect("tool result");
    let id = worker_sleep(&fx).await;
    let text = activity_of(&fx, "worker").await;
    assert!(text.contains("status=running"), "{text}");
    assert!(text.contains("Read src/lib.rs"), "{text}");
    assert!(text.contains("completed"), "{text}");
    assert!(text.contains(&id), "{text}");
    assert!(text.contains("last report: none"), "{text}");
    assert!(text.lines().count() <= 25, "{text}");
}

#[tokio::test]
async fn activity_shows_last_report_digest() {
    let fx = fixture("kas-mcp-activity-report").await;
    let summary = "a".repeat(90);
    fx.app
        .reports()
        .expect("reports")
        .submit(NewReport {
            project: fx.project_id,
            agent: fx.worker_id,
            task: None,
            outcome: ReportOutcome::Failed,
            summary: summary.clone(),
            files_changed: Vec::new(),
            learnings: Vec::new(),
            blockers: None,
        })
        .await
        .expect("submit");
    let text = activity_of(&fx, "worker").await;
    assert!(text.contains("last report: failed"), "{text}");
    assert!(text.contains("1970-01-01T00:00:00Z"), "{text}");
    assert!(text.contains(&"a".repeat(80)), "{text}");
    assert!(!text.contains(&summary), "{text}");
}

#[tokio::test]
async fn activity_waiting_permission_includes_request_id() {
    let fx = fixture("kas-mcp-activity-perm").await;
    fx.agents
        .send_input(fx.worker_id, "need bash".into())
        .await
        .expect("prompt");
    let request_id = PermissionRequestId::from_uuid(fx.app.deps().ids.next_uuid());
    let request = PermissionRequest::new(
        request_id,
        fx.worker_id,
        "Bash".into(),
        "run ls".into(),
        vec![PermissionOption {
            id: "allow".into(),
            label: "ok".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("request");
    fx.app
        .deps()
        .permissions
        .save(&request)
        .await
        .expect("save permission");
    let mut agent = fx
        .app
        .deps()
        .agents
        .get(fx.worker_id)
        .await
        .expect("get")
        .expect("worker");
    agent
        .apply(AgentCommand::PermissionRequested)
        .expect("waiting");
    fx.app.deps().agents.save(&agent).await.expect("save agent");
    let text = activity_of(&fx, &fx.worker_id.to_string()).await;
    assert!(text.contains("waiting_permission"), "{text}");
    assert!(text.contains(&request_id.to_string()), "{text}");
}

#[tokio::test]
async fn activity_waiting_limit_shows_reset() {
    let fx = fixture("kas-mcp-activity-limit").await;
    let resets_at = OffsetDateTime::UNIX_EPOCH + time::Duration::hours(15);
    force_waiting_limit(fx.app.deps().agents.as_ref(), fx.worker_id, Some(resets_at))
        .await
        .expect("waiting");
    fx.limits
        .on_limit_hit(fx.worker_id, LimitKind::Weekly, Some(resets_at))
        .await
        .expect("hit");
    let text = activity_of(&fx, &fx.worker_id.to_string()).await;
    assert!(text.contains("waiting for limit · resumes 15:00"), "{text}");
}

#[tokio::test]
async fn activity_idle_shows_unread_count() {
    let fx = fixture("kas-mcp-activity-idle").await;
    let message = Message::new(
        MessageId::from_uuid(fx.app.deps().ids.next_uuid()),
        fx.project_id,
        Sender::User,
        Recipient::Agent { id: fx.worker_id },
        MessageKind::Note,
        "hold".into(),
        "please look".into(),
        None,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("message");
    fx.app.deps().messages.save(&message).await.expect("save");
    let text = activity_of(&fx, &fx.worker_id.to_string()).await;
    assert!(text.contains("idle with 1 unread"), "{text}");
}

#[tokio::test]
async fn activity_unknown_and_foreign_agent_are_not_found() {
    let fx = fixture("kas-mcp-activity-miss").await;
    let unknown = activity_of(&fx, "00000000-0000-0000-0000-000000000099").await;
    assert!(unknown.contains("not found"), "{unknown}");
    let (_git, other) = create_other_project(&fx).await;
    let foreign = spawn_named(&fx, other.id(), "outsider").await;
    let text = activity_of(&fx, &foreign.to_string()).await;
    assert!(text.contains("not found"), "{text}");
}

#[tokio::test]
async fn coordinator_kills_worker_command_and_hides_foreign() {
    let fx = fixture("kas-mcp-activity-kill").await;
    let id = worker_sleep(&fx).await;
    let killed = call_coord_tool(&fx, "kill_command", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(killed.contains("killed"), "{killed}");

    let (_git, other) = create_other_project(&fx).await;
    let foreign = start_hang(&fx, other.id(), None).await;
    let hidden = call_coord_tool(&fx, "kill_command", &format!(r#"{{"id":"{foreign}"}}"#)).await;
    let missing = call_coord_tool(
        &fx,
        "kill_command",
        r#"{"id":"00000000-0000-0000-0000-000000000099"}"#,
    )
    .await;
    assert!(hidden.contains("not found"), "{hidden}");
    assert!(missing.contains("not found"), "{missing}");
}

#[tokio::test]
async fn worker_cannot_kill_another_workers_command() {
    let fx = fixture("kas-mcp-activity-worker-kill").await;
    let peer = spawn_named(&fx, fx.project_id, "peer").await;
    let run = start_hang(&fx, fx.project_id, Some(peer)).await;
    let text = call_worker_tool(&fx, "kill_command", &format!(r#"{{"id":"{run}"}}"#)).await;
    assert!(text.contains("not found"), "{text}");
}
