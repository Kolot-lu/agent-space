//! WebSocket tests for model settings and provider catalog commands.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_app::testing::{FakeConnector, write_bare_git_dir};
use kas_protocol::{
    AgentKind, Command, CommandOutput, ErrorCode, ModelChoice, ModelDefaults, ModelSettings,
    NewAgent, Outcome, PermissionMode, RequestId,
};
use kas_server::testing::{
    WsStream, connect_welcomed, expect_project_response, expect_success, send_request, serve_ui,
};
use std::sync::Arc;

fn choice(provider: &str, model: &str, effort: Option<&str>) -> ModelChoice {
    ModelChoice {
        provider: provider.into(),
        model: model.into(),
        reasoning_effort: effort.map(str::to_owned),
    }
}

fn defaults(coord: (&str, &str), worker: (&str, &str)) -> ModelDefaults {
    ModelDefaults {
        coordinator: choice(coord.0, coord.1, None),
        worker: choice(worker.0, worker.1, None),
    }
}

fn catalog_connector() -> Arc<FakeConnector> {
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
    connector
}

async fn open() -> WsStream {
    let harness = serve_ui("secret", catalog_connector()).await;
    connect_welcomed(&harness.url, "secret", "kas-server-settings-test").await
}

async fn create_project(ws: &mut WsStream) -> kas_protocol::ProjectId {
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
        },
    )
    .await;
    expect_project_response(ws, RequestId(1)).await
}

async fn request_settings(ws: &mut WsStream, id: u32, command: Command) -> ModelSettings {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::ModelSettings { settings },
        } => settings,
        other => panic!("expected ModelSettings, got {other:?}"),
    }
}

async fn request_model(ws: &mut WsStream, id: u32, command: Command) -> ModelChoice {
    send_request(ws, RequestId(id), command).await;
    match expect_success(ws, RequestId(id)).await {
        Outcome::Success {
            output: CommandOutput::Model { model },
        } => model,
        other => panic!("expected Model, got {other:?}"),
    }
}

#[tokio::test]
async fn list_providers_and_models() {
    let mut ws = open().await;
    send_request(&mut ws, RequestId(10), Command::ListProviders).await;
    let Outcome::Success {
        output: CommandOutput::Providers { providers },
    } = expect_success(&mut ws, RequestId(10)).await
    else {
        panic!("providers");
    };
    assert_eq!(
        providers.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["claude", "cursor", "fake", "no-mcp"]
    );
    assert!(providers.iter().any(|p| p.id == "claude" && p.supports_mcp));
    assert!(
        providers
            .iter()
            .any(|p| p.id == "no-mcp" && !p.supports_mcp)
    );

    send_request(
        &mut ws,
        RequestId(11),
        Command::ListModels {
            provider: "cursor".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Models { provider, models },
    } = expect_success(&mut ws, RequestId(11)).await
    else {
        panic!("models");
    };
    assert_eq!(
        (provider.as_str(), models.len(), models[0].id.as_str()),
        ("cursor", 1, "composer")
    );
    assert_eq!(models[0].reasoning_efforts, ["low", "high"]);
}

#[tokio::test]
async fn set_get_round_trip_global_project_and_role() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let global = request_settings(
        &mut ws,
        20,
        Command::SetGlobalModels {
            defaults: defaults(("claude", "opus"), ("claude", "sonnet")),
        },
    )
    .await;
    assert!(global.project.is_none());
    assert_eq!(global.roles.len(), 0);
    assert_eq!(global.global.coordinator.model, "opus");

    let with_project = request_settings(
        &mut ws,
        21,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "haiku"), ("fake", "fake-model"))),
        },
    )
    .await;
    assert_eq!(
        with_project
            .project
            .as_ref()
            .map(|d| d.coordinator.model.as_str()),
        Some("haiku")
    );

    let with_role = request_settings(
        &mut ws,
        22,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: Some(choice("cursor", "composer", Some("high"))),
        },
    )
    .await;
    assert_eq!(with_role.roles.len(), 1);
    assert_eq!(with_role.roles[0].role, "frontend");
    assert_eq!(
        with_role.roles[0].model.reasoning_effort.as_deref(),
        Some("high")
    );

    let got = request_settings(
        &mut ws,
        23,
        Command::GetModelSettings {
            project: Some(project),
        },
    )
    .await;
    assert!(got.project.is_some());
    assert_eq!(got.roles.len(), 1);
}

#[tokio::test]
async fn clear_project_and_role_with_none() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let _ = request_settings(
        &mut ws,
        20,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "haiku"), ("fake", "fake-model"))),
        },
    )
    .await;
    let _ = request_settings(
        &mut ws,
        21,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: Some(choice("cursor", "composer", None)),
        },
    )
    .await;
    let cleared_role = request_settings(
        &mut ws,
        22,
        Command::SetRoleModel {
            project: project.clone(),
            role: "frontend".into(),
            model: None,
        },
    )
    .await;
    assert_eq!(cleared_role.roles.len(), 0);
    let cleared_project = request_settings(
        &mut ws,
        23,
        Command::SetProjectModels {
            project,
            defaults: None,
        },
    )
    .await;
    assert!(cleared_project.project.is_none());
}

#[tokio::test]
async fn resolve_follows_role_project_global() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    let _ = request_settings(
        &mut ws,
        30,
        Command::SetGlobalModels {
            defaults: defaults(("claude", "opus"), ("claude", "sonnet")),
        },
    )
    .await;
    let from_global = request_model(
        &mut ws,
        31,
        Command::ResolveModel {
            project: project.clone(),
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(from_global.model, "sonnet");

    let _ = request_settings(
        &mut ws,
        32,
        Command::SetProjectModels {
            project: project.clone(),
            defaults: Some(defaults(("claude", "opus"), ("fake", "fake-model"))),
        },
    )
    .await;
    let from_project = request_model(
        &mut ws,
        33,
        Command::ResolveModel {
            project: project.clone(),
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(from_project.model, "fake-model");

    let _ = request_settings(
        &mut ws,
        34,
        Command::SetRoleModel {
            project: project.clone(),
            role: "core".into(),
            model: Some(choice("cursor", "composer", None)),
        },
    )
    .await;
    let from_role = request_model(
        &mut ws,
        35,
        Command::ResolveModel {
            project,
            role: "core".into(),
            kind: AgentKind::Worker,
        },
    )
    .await;
    assert_eq!(
        (from_role.provider.as_str(), from_role.model.as_str()),
        ("cursor", "composer")
    );
}

#[tokio::test]
async fn unknown_project_settings_commands_return_not_found() {
    let mut ws = open().await;
    let missing = kas_protocol::ProjectId::new("00000000-0000-7000-8000-000000000001");
    for (id, command) in [
        (
            60,
            Command::GetModelSettings {
                project: Some(missing.clone()),
            },
        ),
        (
            61,
            Command::SetProjectModels {
                project: missing.clone(),
                defaults: Some(defaults(("claude", "opus"), ("claude", "sonnet"))),
            },
        ),
        (
            62,
            Command::SetRoleModel {
                project: missing.clone(),
                role: "core".into(),
                model: Some(choice("claude", "opus", None)),
            },
        ),
        (
            63,
            Command::ResolveModel {
                project: missing,
                role: "core".into(),
                kind: AgentKind::Worker,
            },
        ),
    ] {
        send_request(&mut ws, RequestId(id), command).await;
        match expect_success(&mut ws, RequestId(id)).await {
            Outcome::Failure { error } => {
                assert_eq!(error.code, ErrorCode::NotFound, "command {id}");
                assert!(
                    error.message.contains("project"),
                    "command {id}: {}",
                    error.message
                );
            }
            Outcome::Success { output } => {
                panic!("expected NotFound for command {id}, got {output:?}")
            }
        }
    }
}

#[tokio::test]
async fn validation_error_maps_to_error_frame() {
    let mut ws = open().await;
    send_request(
        &mut ws,
        RequestId(40),
        Command::SetGlobalModels {
            defaults: ModelDefaults {
                coordinator: choice("no-mcp", "plain", None),
                worker: choice("claude", "sonnet", None),
            },
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(40)).await {
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::BadRequest);
            assert!(error.message.contains("MCP"));
        }
        Outcome::Success { output } => panic!("expected failure, got {output:?}"),
    }
}

#[tokio::test]
async fn spawn_agent_records_last_used() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    send_request(
        &mut ws,
        RequestId(50),
        Command::SpawnAgent {
            project: project.clone(),
            agent: NewAgent {
                name: "worker".into(),
                role: "core".into(),
                kind: AgentKind::Worker,
                model: choice("claude", "haiku", None),
                permission_mode: PermissionMode::Manual,
                task: None,
            },
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut ws, RequestId(50)).await,
        Outcome::Success {
            output: CommandOutput::Agent { .. }
        }
    ));
    let settings = request_settings(
        &mut ws,
        51,
        Command::GetModelSettings {
            project: Some(project),
        },
    )
    .await;
    let last = settings.last_used.expect("last used");
    assert_eq!(
        (last.provider.as_str(), last.model.as_str()),
        ("claude", "haiku")
    );
}
