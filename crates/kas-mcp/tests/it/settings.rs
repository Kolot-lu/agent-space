//! Settings and onboarding MCP tools: safe apply, sensitive pending, no secret values.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::LIST_BODY;
use super::common::fixture::fixture;
use super::common::http::{
    call_coord_tool, call_worker_tool, combined_router, post_ok, router_for, tool_names, tool_text,
};
use kas_app::NewSecret;
use kas_domain::{RepoFindings, RuleScope, SecretEnv, SecretName, SecretScope, SecretValue};
use kas_mcp::ToolsetKind;

const SEEDED: &str = "fake-mcp-settings-secret-value";

#[tokio::test]
async fn coordinator_and_worker_tool_names_omit_approve_reject_retry() {
    let fx = fixture("kas-mcp-settings-names").await;
    for (kind, token) in [
        (ToolsetKind::Coordinator, "tok-coord"),
        (ToolsetKind::Worker, "tok-worker"),
    ] {
        let listed = post_ok(router_for(&fx, kind), token, LIST_BODY).await;
        let names = tool_names(&listed);
        assert!(!names.is_empty(), "{names:?}");
        for name in &names {
            let lower = name.to_ascii_lowercase();
            assert!(
                name == "retry_merge"
                    || (!lower.contains("approve")
                        && !lower.contains("reject")
                        && !lower.contains("retry")),
                "tool name `{name}` looks like an approval path"
            );
        }
    }
}

#[tokio::test]
async fn a_new_role_without_repository_access_gets_a_hint() {
    let fx = fixture("kas-mcp-settings-access").await;
    let args = r#"{"role":"docs,lead","provider":"fake","model":"role-model"}"#;
    let reply = call_coord_tool(&fx, "set_role_model", args).await;
    assert!(
        reply.contains("no repository access was chosen for role docs"),
        "{reply}"
    );
    assert!(!reply.contains("chosen for role lead"), "{reply}");
    let removed = call_coord_tool(&fx, "set_role_model", r#"{"role":"docs","remove":true}"#).await;
    assert!(
        !removed.contains("no repository access was chosen"),
        "{removed}"
    );
}

#[tokio::test]
async fn propose_applies_safe_and_leaves_sensitive_pending() {
    let fx = fixture("kas-mcp-settings-propose").await;
    let repo = project_repo(&fx).await;
    let args = format!(
        r#"{{"reason":"role and primary repo","items":[{{"type":"set_role_model","role":"lead","choice":{{"provider":"fake","model":"role-model","reasoning_effort":null}}}},{{"type":"set_primary_repo","repo":"{repo}"}}]}}"#
    );
    let proposed = call_coord_tool(&fx, "propose_settings_change", &args).await;
    assert!(proposed.starts_with("changeset "), "{proposed}");
    assert!(proposed.contains("0 applied"), "{proposed}");
    assert!(
        proposed.contains("1 waiting for approval (sensitive)"),
        "{proposed}"
    );
    let listed = call_coord_tool(&fx, "get_project_settings", r#"{"section":"changesets"}"#).await;
    let id = listed
        .lines()
        .find_map(|line| line.strip_prefix("changeset "))
        .and_then(|rest| rest.split(':').next())
        .expect("changeset id");
    let status = call_coord_tool(&fx, "changeset_status", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(
        status.contains("set_primary_repo sensitive pending"),
        "{status}"
    );
    assert!(
        !status.contains("set_primary_repo sensitive applied"),
        "{status}"
    );
    let listed_tools = post_ok(
        router_for(&fx, ToolsetKind::Coordinator),
        "tok-coord",
        LIST_BODY,
    )
    .await;
    let names = tool_names(&listed_tools);
    assert!(
        !names.iter().any(|name| name.contains("approve")),
        "{names:?}"
    );
}

#[tokio::test]
async fn worker_token_cannot_propose_settings_change() {
    let fx = fixture("kas-mcp-settings-worker").await;
    let router = combined_router(&fx);
    let body = r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"propose_settings_change","arguments":{"reason":"no","items":[{"type":"start_indexing"}]}}}"#;
    let response = post_ok(router, "tok-worker", body).await;
    let text = format!("{response}{}", tool_text(&response));
    assert!(
        text.contains("coordinator toolset required") || text.contains("error"),
        "{text}"
    );
}

#[tokio::test]
async fn worker_get_my_settings_shows_role_and_rules() {
    let fx = fixture("kas-mcp-settings-mine").await;
    fx.app
        .rules()
        .expect("rules")
        .add_by_user(
            fx.project_id,
            kas_app::RuleInput {
                title: "Keep worker tests green".into(),
                body: "Keep worker tests green".into(),
                scope: RuleScope::Project,
                tags: Vec::new(),
                reason: None,
            },
        )
        .await
        .expect("rule");
    let text = call_worker_tool(&fx, "get_my_settings", "{}").await;
    assert!(text.contains("role: core"), "{text}");
    assert!(text.contains("Keep worker tests green"), "{text}");
}

#[tokio::test]
async fn project_settings_list_secret_names_without_values() {
    let fx = fixture("kas-mcp-settings-secrets").await;
    fx.app
        .secrets()
        .expect("secrets")
        .create(
            fx.project_id,
            NewSecret {
                name: SecretName::new("DB_PASSWORD").expect("name"),
                description: "database".into(),
                scope: SecretScope::Project,
                env: SecretEnv::new("dev").expect("env"),
                roles: None,
            },
            SecretValue::new(SEEDED).expect("value"),
        )
        .await
        .expect("create");
    let text = call_coord_tool(&fx, "get_project_settings", r#"{"section":"secrets"}"#).await;
    assert!(text.contains("DB_PASSWORD"), "{text}");
    assert!(!text.contains(SEEDED), "{text}");
}

#[tokio::test]
async fn onboard_project_returns_one_changeset_line() {
    let fx = fixture("kas-mcp-settings-onboard").await;
    let repo_root = fx
        .app
        .projects()
        .get(fx.project_id)
        .await
        .expect("project")
        .repos()
        .first()
        .expect("repo")
        .path()
        .to_path_buf();
    fx.detector
        .insert(repo_root.clone(), scanned_repo(&repo_root));
    let text = call_coord_tool(&fx, "onboard_project", "{}").await;
    assert!(text.starts_with("onboarding "), "{text}");
    assert!(text.contains("repos"), "{text}");
    let id = text
        .strip_prefix("onboarding ")
        .and_then(|rest| rest.split(':').next())
        .expect("changeset id");
    let status = call_coord_tool(&fx, "changeset_status", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(status.contains("start_indexing"), "{status}");
    let findings = call_coord_tool(
        &fx,
        "get_onboarding_findings",
        &format!(r#"{{"id":"{id}"}}"#),
    )
    .await;
    assert!(findings.contains("stack:"), "{findings}");
}

#[tokio::test]
async fn undo_change_restores_a_role_model() {
    let fx = fixture("kas-mcp-settings-undo").await;
    let before = fx.settings.role_override(
        fx.project_id,
        &kas_domain::RoleName::new("lead").expect("role"),
    );
    let args = r#"{"reason":"lead model","items":[{"type":"set_role_model","role":"lead","choice":{"provider":"fake","model":"role-model","reasoning_effort":null}}]}"#;
    let proposed = call_coord_tool(&fx, "propose_settings_change", args).await;
    assert!(proposed.contains("0 applied"), "{proposed}");
    let sheets = fx
        .app
        .changesets()
        .expect("changesets")
        .list(fx.project_id, false, 5)
        .await
        .expect("list");
    let id = sheets.first().expect("changeset").id().to_string();
    let undone = call_coord_tool(&fx, "undo_change", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert!(undone.contains("0 undone"), "{undone}");
    let after = fx.settings.role_override(
        fx.project_id,
        &kas_domain::RoleName::new("lead").expect("role"),
    );
    assert_eq!(after, before);
}

#[tokio::test]
async fn writer_tools_refuse_while_autonomy_stopped() {
    let fx = fixture("kas-mcp-settings-stopped").await;
    fx.app
        .autonomy()
        .expect("autonomy")
        .pause(fx.project_id)
        .await
        .expect("pause");
    let stopped = "autonomy stopped (user paused) — ask the user to resume";
    let proposed = call_coord_tool(
        &fx,
        "propose_settings_change",
        r#"{"reason":"blocked","items":[{"type":"start_indexing"}]}"#,
    )
    .await;
    assert_eq!(proposed, stopped);
    let onboarded = call_coord_tool(&fx, "onboard_project", "{}").await;
    assert_eq!(onboarded, stopped);
}

async fn project_repo(fx: &super::common::fixture::Fixture) -> String {
    fx.app
        .projects()
        .get(fx.project_id)
        .await
        .expect("project")
        .repos()
        .first()
        .expect("repo")
        .id()
        .to_string()
}

fn scanned_repo(root: &std::path::Path) -> RepoFindings {
    RepoFindings {
        icons: Vec::new(),
        root: root.to_path_buf(),
        git: None,
        stack: vec![kas_domain::StackItem {
            kind: kas_domain::StackKind::Rust,
            manifest: "Cargo.toml".into(),
            name: Some("demo".into()),
        }],
        rule_files: Vec::new(),
        env_files: Vec::new(),
        mcp_configs: Vec::new(),
        skills: Vec::new(),
        plan_files: Vec::new(),
        commands: Vec::new(),
        truncated: true,
    }
}
