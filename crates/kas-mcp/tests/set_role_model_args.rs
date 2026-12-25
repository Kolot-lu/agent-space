//! `set_role_model` / `update_project` schema and argument behaviour.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "it/common/mod.rs"]
mod common;

use common::fixture::fixture;
use common::http::{call_coord_tool, post_ok, router_for, tool_schema};
use common::{INIT_BODY, LIST_BODY};
use kas_domain::PROJECT_DESCRIPTION_MAX_CHARS;
use kas_mcp::ToolsetKind;

#[tokio::test]
async fn update_project_schema_and_error_name_description_max() {
    let fx = fixture("kas-mcp-set-role-wt").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(router.clone(), "tok-coord", INIT_BODY).await;
    let listed = post_ok(router, "tok-coord", LIST_BODY).await;
    let tool = tool_schema(&listed, "update_project").expect("update_project");
    let schema_text = tool.to_string();
    let max = PROJECT_DESCRIPTION_MAX_CHARS.to_string();
    assert!(
        schema_text.contains(&max),
        "schema must mention max {max}: {schema_text}"
    );
    assert!(
        schema_text.to_ascii_lowercase().contains("max"),
        "schema must say max: {schema_text}"
    );
    let too_long = "a".repeat(PROJECT_DESCRIPTION_MAX_CHARS + 72);
    let err = call_coord_tool(
        &fx,
        "update_project",
        &format!(r#"{{"description":"{too_long}"}}"#),
    )
    .await;
    assert!(
        err.contains(&format!(
            "description is too long (max {PROJECT_DESCRIPTION_MAX_CHARS} characters, got {})",
            PROJECT_DESCRIPTION_MAX_CHARS + 72
        )),
        "err={err}"
    );
}

#[tokio::test]
async fn set_role_model_schema_and_args_table() {
    let fx = fixture("kas-mcp-set-role-wt2").await;
    let router = router_for(&fx, ToolsetKind::Coordinator);
    let _ = post_ok(router.clone(), "tok-coord", INIT_BODY).await;
    let listed = post_ok(router, "tok-coord", LIST_BODY).await;
    let tool = tool_schema(&listed, "set_role_model").expect("set_role_model");
    let desc = tool
        .get("description")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    assert!(
        desc.contains("resolved worker") && desc.contains("get_model_settings"),
        "desc={desc}"
    );
    assert!(
        tool.to_string().contains("remove"),
        "schema must expose remove: {tool}"
    );

    let cases: &[(&str, &str, &str)] = &[
        ("omit model", r#"{"role":"core"}"#, "model is required"),
        (
            "remove with model",
            r#"{"role":"core","remove":true,"model":"role-model","provider":"fake"}"#,
            "remove cannot be combined",
        ),
        (
            "set model",
            r#"{"role":"core","provider":"fake","model":"role-model"}"#,
            "role core provider=fake model=role-model",
        ),
        (
            "remove override",
            r#"{"role":"core","remove":true}"#,
            "role core provider=fake model=resolved-worker (no override; project default)",
        ),
    ];
    for (label, args, expect) in cases {
        let text = call_coord_tool(&fx, "set_role_model", args).await;
        assert!(
            text.contains(expect),
            "{label}: expected `{expect}` in `{text}`"
        );
    }
    let after_remove = call_coord_tool(&fx, "get_model_settings", "{}").await;
    assert!(
        !after_remove.contains("role core provider=fake model=role-model"),
        "after_remove={after_remove}"
    );
}
