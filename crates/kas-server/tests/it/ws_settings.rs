//! WebSocket tests for model settings and provider catalog commands.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

pub(crate) use kas_app::testing::{FakeConnector, write_bare_git_dir};
pub(crate) use kas_app::{ProviderAvailability, ProviderInfo};
pub(crate) use kas_domain::ProviderId;
pub(crate) use kas_protocol::{
    AgentKind, Command, CommandOutput, ErrorCode, ModelChoice, ModelDefaults, ModelSettings,
    NewAgent, Outcome, PermissionMode, ProviderAvailability as WireAvailability, RequestId,
};
pub(crate) use kas_server::testing::{
    WsStream, connect_welcomed, expect_project_response, expect_success, send_request, serve_ui,
};
pub(crate) use std::sync::Arc;

pub(crate) fn choice(provider: &str, model: &str, effort: Option<&str>) -> ModelChoice {
    ModelChoice {
        provider: provider.into(),
        model: model.into(),
        reasoning_effort: effort.map(str::to_owned),
    }
}

pub(crate) fn defaults(coord: (&str, &str), worker: (&str, &str)) -> ModelDefaults {
    ModelDefaults {
        coordinator: choice(coord.0, coord.1, None),
        worker: choice(worker.0, worker.1, None),
    }
}

pub(crate) fn catalog_connector() -> Arc<FakeConnector> {
    let connector = Arc::new(FakeConnector::new());
    connector
        .allow_model("claude", "opus", &[], true)
        .expect("opus");
    connector
        .allow_model("claude", "sonnet", &[], true)
        .expect("sonnet");
    connector
        .allow_model("claude", "haiku", &[], true)
        .expect("haiku");
    connector
        .allow_model("cursor", "composer", &["low", "high"], true)
        .expect("composer");
    connector
        .allow_model("fake", "fake-model", &[], true)
        .expect("fake-model");
    connector
        .allow_model("no-mcp", "plain", &[], false)
        .expect("no-mcp");
    for (id, display_name, supports_mcp) in [
        ("claude", "Claude Code", true),
        ("cursor", "Cursor Agent", true),
        ("fake", "Fake agent (testing)", true),
        ("no-mcp", "no-mcp", false),
    ] {
        connector.register_info(ProviderInfo {
            id: ProviderId::new(id).expect("id"),
            display_name: display_name.into(),
            supports_mcp,
            availability: ProviderAvailability::Available,
            skills_dir: None,
            env_deny: None,
        });
    }
    connector
        .register_planned("codex", "Codex CLI")
        .expect("codex");
    connector
}

pub(crate) async fn open() -> WsStream {
    let harness = serve_ui("secret", catalog_connector()).await;
    connect_welcomed(&harness.url, "secret", "kas-server-settings-test").await
}

pub(crate) async fn create_project(ws: &mut WsStream) -> kas_protocol::ProjectId {
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let path = git.path().to_string_lossy().into_owned();
    std::mem::forget(git);
    send_request(
        ws,
        RequestId(1),
        Command::CreateProject {
            name: "Demo".into(),
            path,
            description: None,
            icon: None,
        },
    )
    .await;
    expect_project_response(ws, RequestId(1)).await
}

pub(crate) async fn request_settings(
    ws: &mut WsStream,
    id: u32,
    command: Command,
) -> ModelSettings {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::ModelSettings { settings },
        } => settings,
        other => panic!("expected ModelSettings, got {other:?}"),
    }
}

pub(crate) async fn request_model(ws: &mut WsStream, id: u32, command: Command) -> ModelChoice {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::Model { model },
        } => model,
        other => panic!("expected Model, got {other:?}"),
    }
}

#[path = "ws_settings/catalog.rs"]
mod catalog;
#[path = "ws_settings/errors.rs"]
mod errors;
#[path = "ws_settings/mutate.rs"]
mod mutate;
#[path = "ws_settings/resolve.rs"]
mod resolve;
