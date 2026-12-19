use super::*;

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
        ["claude", "codex", "cursor", "fake", "no-mcp"]
    );
    let claude = providers.iter().find(|p| p.id == "claude").expect("claude");
    assert_eq!(claude.display_name, "Claude Code");
    assert!(claude.supports_mcp);
    assert_eq!(claude.availability, WireAvailability::Available);
    let codex = providers.iter().find(|p| p.id == "codex").expect("codex");
    assert_eq!(codex.display_name, "Codex CLI");
    assert!(!codex.supports_mcp);
    assert_eq!(codex.availability, WireAvailability::Planned);
    assert!(
        providers
            .iter()
            .any(|p| p.id == "no-mcp" && !p.supports_mcp)
    );

    let (provider, models, source, discovered_at) =
        request_models(&mut ws, RequestId(11), "cursor").await;
    assert_eq!(
        (provider.as_str(), models.len(), models[0].id.as_str()),
        ("cursor", 1, "composer")
    );
    assert_eq!(models[0].reasoning_efforts, ["low", "high"]);
    assert_eq!(source, "fallback");
    assert!(discovered_at.is_none());

    let (provider, models, source, _) = request_models(&mut ws, RequestId(12), "codex").await;
    assert_eq!(provider.as_str(), "codex");
    assert_eq!(models, []);
    assert_eq!(source, "fallback");
}

#[tokio::test]
async fn refresh_models_returns_discovered() {
    use kas_app::ports::ModelOption;
    use kas_app::{SecretStore, SettingsRepo};
    use kas_domain::{ModelId, ProviderId, SecretKey, SecretValue};
    use kas_server::testing::{connect_welcomed, serve_ui};
    use std::path::PathBuf;

    let connector = catalog_connector();
    let harness = serve_ui("secret", Arc::clone(&connector)).await;
    let provider = ProviderId::new("claude").expect("id");
    harness
        .settings_repo
        .save_provider_binary(&provider, PathBuf::from("/bin/claude").as_path())
        .await
        .expect("binary");
    harness
        .secrets
        .set(
            &SecretKey::provider_api_key(&provider),
            SecretValue::new("test-api-key").expect("secret"),
        )
        .expect("key");
    harness.setup_probe.set_version(Some("9.9.9".into()));
    harness.discovery.set_models(
        &provider,
        vec![ModelOption {
            id: ModelId::new("opus").expect("model"),
            display_name: Some("Opus".into()),
            reasoning_efforts: Vec::new(),
        }],
    );
    let mut ws = connect_welcomed(&harness.url, "secret", "refresh-test").await;
    send_request(
        &mut ws,
        RequestId(30),
        Command::RefreshModels {
            provider: "claude".into(),
        },
    )
    .await;
    let (provider, models, source, discovered_at) =
        parse_models(expect_success(&mut ws, RequestId(30)).await, "refresh");
    assert_eq!(provider, "claude");
    assert_eq!(source, "discovered");
    assert!(discovered_at.is_some());
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "opus");
    assert_eq!(models[0].display_name.as_deref(), Some("Opus"));
}

async fn request_models(
    ws: &mut WsStream,
    id: RequestId,
    provider: &str,
) -> (
    String,
    Vec<kas_protocol::ModelOption>,
    String,
    Option<kas_protocol::UnixMillis>,
) {
    send_request(
        ws,
        id,
        Command::ListModels {
            provider: provider.into(),
        },
    )
    .await;
    parse_models(expect_success(ws, id).await, "models")
}

fn parse_models(
    outcome: Outcome,
    label: &str,
) -> (
    String,
    Vec<kas_protocol::ModelOption>,
    String,
    Option<kas_protocol::UnixMillis>,
) {
    let Outcome::Success {
        output:
            CommandOutput::Models {
                provider,
                models,
                source,
                discovered_at,
            },
    } = outcome
    else {
        panic!("{label}");
    };
    (provider, models, source, discovered_at)
}

#[tokio::test]
async fn spawn_planned_provider_returns_validation_error() {
    let mut ws = open().await;
    let project = create_project(&mut ws).await;
    send_request(
        &mut ws,
        RequestId(20),
        Command::SpawnAgent {
            project,
            agent: NewAgent {
                name: "worker".into(),
                role: "core".into(),
                kind: AgentKind::Worker,
                model: choice("codex", "gpt-5", None),
                permission_mode: PermissionMode::Manual,
                task: None,
            },
        },
    )
    .await;
    match expect_success(&mut ws, RequestId(20)).await {
        Outcome::Failure { error } => {
            assert_eq!(error.code, ErrorCode::BadRequest);
            assert!(
                error
                    .message
                    .contains("Provider `codex` is not supported yet"),
                "{}",
                error.message
            );
        }
        Outcome::Success { output } => panic!("expected failure, got {output:?}"),
    }
}
