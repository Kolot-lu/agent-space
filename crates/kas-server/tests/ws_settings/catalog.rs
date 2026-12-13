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

    send_request(
        &mut ws,
        RequestId(12),
        Command::ListModels {
            provider: "codex".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::Models { provider, models },
    } = expect_success(&mut ws, RequestId(12)).await
    else {
        panic!("planned models");
    };
    assert_eq!(provider.as_str(), "codex");
    assert_eq!(models, []);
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
