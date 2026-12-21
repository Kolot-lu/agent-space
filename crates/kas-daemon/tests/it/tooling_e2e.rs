//! Approve a requested MCP server, then a worker session receives the resolved secret.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{
    AgentKind, ChangesetId, Command, CommandOutput, ProjectId, SecretScopeDto, SensitiveString,
};
use serde_json::json;
use std::time::Duration;

const LEAK: &str = "fake-mcp-e2e-secret-value";

#[tokio::test]
async fn approved_mcp_server_reaches_worker_session_without_leaking() {
    let mut boot = crate::common::boot().await;
    create_github_secret(&mut boot.ui, &boot.project).await;
    let requested = request_github(&boot).await;
    approve_request(&mut boot.ui, &boot.project, &requested).await;
    let listed = list_github_without_value(&boot).await;
    spawn_core_worker(&mut boot.ui, &boot.project).await;
    assert_session_has_github(boot.data.path()).await;
    assert_surfaces_omit_leak(&mut boot, &[requested, listed]).await;
}

async fn create_github_secret(ui: &mut crate::common::SeenUi, project: &ProjectId) {
    match ui
        .request(
            3,
            Command::CreateSecret {
                project: project.clone(),
                name: "GITHUB_PAT".into(),
                description: "github".into(),
                scope: SecretScopeDto::Project,
                env: "default".into(),
                value: SensitiveString::new(LEAK),
                roles: None,
            },
        )
        .await
    {
        CommandOutput::Secret { .. } => {}
        other => panic!("expected Secret, got {other:?}"),
    }
}

async fn request_github(boot: &crate::common::Boot) -> String {
    let requested = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "request_mcp_server",
        &json!({
            "catalog": "github",
            "roles": ["core"],
            "reason": "need github",
            "secrets": { "GITHUB_PERSONAL_ACCESS_TOKEN": "GITHUB_PAT" }
        }),
    )
    .await;
    assert!(
        requested.contains("waiting for the user's approval"),
        "{requested}"
    );
    requested
}

async fn approve_request(ui: &mut crate::common::SeenUi, project: &ProjectId, requested: &str) {
    let sheet_id = requested
        .split_whitespace()
        .nth(1)
        .expect("changeset id")
        .to_owned();
    match ui
        .request(
            4,
            Command::ApproveChange {
                project: project.clone(),
                id: ChangesetId::new(sheet_id),
                index: None,
            },
        )
        .await
    {
        CommandOutput::Changeset { .. } => {}
        other => panic!("expected Changeset, got {other:?}"),
    }
}

async fn list_github_without_value(boot: &crate::common::Boot) -> String {
    let listed = crate::common::call_tool_ok(
        boot.relay.mcp_router.clone(),
        &boot.token,
        "list_mcp_servers",
        &json!({}),
    )
    .await;
    assert!(listed.contains("github"), "{listed}");
    assert!(listed.contains("GITHUB_PAT"), "{listed}");
    listed
}

async fn spawn_core_worker(ui: &mut crate::common::SeenUi, project: &ProjectId) {
    match ui
        .request(
            5,
            Command::SpawnAgent {
                project: project.clone(),
                agent: crate::common::relay_agent("core", AgentKind::Worker),
            },
        )
        .await
    {
        CommandOutput::Agent { .. } => {}
        other => panic!("expected Agent, got {other:?}"),
    }
}

async fn assert_session_has_github(data: &std::path::Path) {
    let recorded = wait_for_log(&data.join("onboard-script.mcp.jsonl")).await;
    assert!(recorded.contains("\"name\":\"github\""), "{recorded}");
    assert!(recorded.contains(LEAK), "{recorded}");
}

async fn assert_surfaces_omit_leak(boot: &mut crate::common::Boot, mcp_texts: &[String]) {
    match boot
        .ui
        .request(
            6,
            Command::ListFeed {
                project: boot.project.clone(),
                before: None,
                limit: Some(100),
            },
        )
        .await
    {
        CommandOutput::Feed { entries } => {
            let feed = serde_json::to_string(&entries).expect("feed");
            assert!(crate::common::text_omits(&feed, &[LEAK]), "{feed}");
        }
        other => panic!("expected Feed, got {other:?}"),
    }
    for frame in &boot.ui.seen {
        assert!(crate::common::text_omits(frame, &[LEAK]), "{frame}");
    }
    for text in mcp_texts {
        assert!(crate::common::text_omits(text, &[LEAK]), "{text}");
    }
    crate::common::sqlite_omits(boot.data.path(), &[LEAK]);
}

async fn wait_for_log(path: &std::path::Path) -> String {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(text) = std::fs::read_to_string(path)
            && text.contains("\"name\":\"github\"")
        {
            return text;
        }
        if tokio::time::Instant::now() >= deadline {
            return std::fs::read_to_string(path).unwrap_or_default();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
