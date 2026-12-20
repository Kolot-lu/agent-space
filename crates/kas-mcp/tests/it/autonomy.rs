//! Coordinator autonomy guard and `get_autonomy` text.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::call_coord_tool;
use kas_domain::{PermissionOption, PermissionOptionKind, PermissionRequest, PermissionRequestId};

#[tokio::test]
async fn guarded_tools_refuse_while_stopped_and_work_after_resume() {
    let fx = fixture("kas-mcp-autonomy-wt").await;
    let autonomy = fx.app.autonomy().expect("autonomy");
    autonomy.pause(fx.project_id).await.expect("pause");

    let stopped = "autonomy stopped (user paused) — ask the user to resume";
    let created = call_coord_tool(&fx, "create_task", r#"{"title":"blocked","role":"core"}"#).await;
    assert_eq!(created, stopped);
    let spawned = call_coord_tool(&fx, "spawn_agent", r#"{"name":"blocked","role":"core"}"#).await;
    assert_eq!(spawned, stopped);
    let assigned = call_coord_tool(
        &fx,
        "assign_task",
        r#"{"task":"00000000-0000-0000-0000-000000000001"}"#,
    )
    .await;
    assert_eq!(assigned, stopped);
    let sent = call_coord_tool(
        &fx,
        "send_input",
        &format!(r#"{{"agent":"{}","text":"hi"}}"#, fx.worker_id),
    )
    .await;
    assert_eq!(sent, stopped);

    let listed = call_coord_tool(&fx, "list_agents", "{}").await;
    assert!(
        listed.contains("coord") || listed.contains("hand"),
        "{listed}"
    );

    autonomy.resume(fx.project_id).await.expect("resume");
    let created = call_coord_tool(&fx, "create_task", r#"{"title":"after","role":"core"}"#).await;
    assert!(
        created.contains("created") || created.contains("after"),
        "{created}"
    );
}

#[tokio::test]
async fn get_autonomy_describes_mode_state_and_budget() {
    let fx = fixture("kas-mcp-autonomy-text").await;
    let text = call_coord_tool(&fx, "get_autonomy", "{}").await;
    assert!(text.contains("mode: manual"), "{text}");
    assert!(text.contains("state: running"), "{text}");
    assert!(text.contains("failure limit: 3"), "{text}");
    assert!(text.contains("budget: tokens"), "{text}");
}

#[tokio::test]
async fn coordinator_cannot_answer_its_own_permission() {
    let fx = fixture("kas-mcp-autonomy-perm").await;
    let id = PermissionRequestId::from_uuid(fx.coord_id.as_uuid());
    let request = PermissionRequest::new(
        id,
        fx.coord_id,
        "Shell".into(),
        "run".into(),
        vec![PermissionOption {
            id: "allow-once".into(),
            label: "Allow once".into(),
            kind: PermissionOptionKind::AllowOnce,
        }],
        time::OffsetDateTime::UNIX_EPOCH,
    )
    .expect("request");
    fx.app
        .deps()
        .permissions
        .save(&request)
        .await
        .expect("save");
    let text = call_coord_tool(
        &fx,
        "answer_permission",
        &format!(r#"{{"id":"{id}","choice":"allow-once"}}"#),
    )
    .await;
    assert!(
        text.contains("coordinator may not answer its own permission request"),
        "{text}"
    );
    let autonomy = fx.app.autonomy().expect("autonomy");
    let snap = autonomy.get(fx.project_id).await.expect("get");
    assert!(snap.state.is_stopped());
}
