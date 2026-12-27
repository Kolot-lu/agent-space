//! A fresh project's first model calls succeed against discovered Claude and Cursor catalogs.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::{Fixture, fixture, register_catalog};
use super::common::http::{post_ok, router_for, tool_call_body, tool_text};
use kas_app::{ModelCatalogRepo, ModelOption, StoredModelCatalog};
use kas_domain::{ModelId, ProviderId, ReasoningEffort};
use kas_mcp::ToolsetKind;
use time::OffsetDateTime;

const GROK: &str = "grok-4.7[context=256k,reasoning_effort=high,fast=true]";

fn option(id: &str, name: &str, efforts: &[&str]) -> ModelOption {
    ModelOption {
        id: ModelId::new(id).unwrap(),
        display_name: Some(name.to_owned()),
        reasoning_efforts: efforts
            .iter()
            .map(|effort| ReasoningEffort::new(*effort).unwrap())
            .collect(),
    }
}

/// Fixture with Claude and Cursor connected and their discovered catalogs stored.
async fn connected_fixture(leaf: &str) -> Fixture {
    let fx = fixture(leaf).await;
    register_catalog(&fx.connector, "cursor", &["default[]"]);
    let claude_efforts = ["low", "medium", "high", "xhigh", "max"];
    let catalogs = [
        (
            "claude",
            vec![
                option("default", "Default (recommended)", &claude_efforts),
                option("opus", "Opus 5.5", &claude_efforts),
                option("sonnet", "Sonnet 5.5", &claude_efforts),
            ],
        ),
        (
            "cursor",
            vec![
                option("default[]", "Auto", &[]),
                option(GROK, "Grok 4.7", &["high"]),
            ],
        ),
    ];
    for (provider, models) in catalogs {
        fx.model_catalogs
            .save(&StoredModelCatalog {
                provider: ProviderId::new(provider).unwrap(),
                models,
                provider_version: None,
                discovered_at: OffsetDateTime::UNIX_EPOCH,
            })
            .await
            .unwrap();
    }
    fx
}

/// Calls a coordinator tool and fails the test when the result is an error.
async fn call_ok(fx: &Fixture, name: &str, args: &str) -> String {
    let response = post_ok(
        router_for(fx, ToolsetKind::Coordinator),
        "tok-coord",
        &tool_call_body(name, args),
    )
    .await;
    let text = tool_text(&response);
    let is_error = response
        .pointer("/result/isError")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    assert!(!is_error, "{name} {args} failed: {text}");
    text
}

#[tokio::test]
async fn list_models_tells_the_coordinator_what_to_pass() {
    let fx = connected_fixture("kas-mcp-model-choices-list").await;
    let listed = call_ok(&fx, "list_models", "{}").await;
    let first = listed.lines().next().expect("hint line");
    assert!(first.contains("reasoning_effort"), "{listed}");
    assert!(
        listed.contains("opus efforts=[low,medium,high,xhigh,max]"),
        "{listed}"
    );
    assert!(
        listed.contains(&format!("{GROK} efforts=[high]")),
        "{listed}"
    );
}

#[tokio::test]
async fn fresh_project_role_model_calls_succeed() {
    let fx = connected_fixture("kas-mcp-model-choices-roles").await;
    call_ok(&fx, "get_model_settings", "{}").await;
    let calls = [
        (
            r#"{"role":"backend","provider":"claude","model":"opus","reasoning_effort":"xhigh"}"#,
            "role backend provider=claude model=opus effort=xhigh",
        ),
        (
            r#"{"role":"docs","provider":"claude","model":"sonnet","reasoning_effort":"high"}"#,
            "role docs provider=claude model=sonnet effort=high",
        ),
        (
            r#"{"role":"frontend","provider":"cursor","model":"default","reasoning_effort":"high"}"#,
            "note: reasoning effort `high` ignored: `default` has no effort options",
        ),
        (
            r#"{"role":"infra","provider":"cursor","model":"grok-4.7","reasoning_effort":"high"}"#,
            "note: model `grok-4.7` saved as `grok-4.7[context=256k,reasoning_effort=high,fast=true]`",
        ),
    ];
    for (args, expected) in calls {
        let text = call_ok(&fx, "set_role_model", args).await;
        assert!(text.contains(expected), "{args}: {text}");
        assert!(!text.contains("default[]"), "{args}: {text}");
        assert!(!text.contains("resolved "), "no settings table: {text}");
    }
    let frontend = fx
        .settings
        .role_override(
            fx.project_id,
            &kas_domain::RoleName::new("frontend").unwrap(),
        )
        .expect("frontend");
    assert_eq!(frontend.model.as_str(), "default[]");
    assert_eq!(frontend.reasoning_effort, None);
}

#[tokio::test]
async fn one_call_sets_several_roles_and_names_only_them() {
    let fx = connected_fixture("kas-mcp-model-choices-many").await;
    call_ok(
        &fx,
        "set_role_model",
        r#"{"role":"docs","provider":"claude","model":"sonnet"}"#,
    )
    .await;
    let text = call_ok(
        &fx,
        "set_role_model",
        r#"{"role":"web, api","provider":"cursor","model":"default"}"#,
    )
    .await;
    let changed: Vec<_> = text
        .lines()
        .filter(|line| !line.starts_with("note: "))
        .collect();
    assert_eq!(
        changed,
        [
            "role web provider=cursor model=default",
            "role api provider=cursor model=default",
        ],
        "{text}"
    );
}

#[tokio::test]
async fn onboarding_role_proposals_apply_without_failures() {
    let fx = connected_fixture("kas-mcp-model-choices-onboarding").await;
    let args = r#"{"reason":"roles for the stacks found","items":[
        {"type":"set_role_model","role":"backend","choice":{"provider":"claude","model":"opus","reasoning_effort":"high"}},
        {"type":"set_role_model","role":"frontend","choice":{"provider":"cursor","model":"default","reasoning_effort":null}}
    ]}"#;
    let proposed = call_ok(&fx, "propose_settings_change", args).await;
    assert!(!proposed.contains("failed"), "{proposed}");
    assert!(proposed.starts_with("changeset "), "{proposed}");
    assert_eq!(
        proposed.lines().skip(1).collect::<Vec<_>>(),
        ["0 applied", "1 applied"]
    );
    let settings = call_ok(&fx, "get_model_settings", "{}").await;
    assert!(
        settings.contains("role backend provider=claude model=opus effort=high"),
        "{settings}"
    );
    assert!(
        settings.contains("role frontend provider=cursor model=default[]"),
        "{settings}"
    );
}
