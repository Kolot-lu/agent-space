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
