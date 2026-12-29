use super::*;
use std::path::PathBuf;

#[tokio::test]
async fn state_mapping_table() {
    let fixture = fixture();
    let claude = provider("claude");
    let status = fixture.service.status(&claude).await.expect("status");
    assert_eq!(status.state, ProviderSetupState::NotInstalled);
    assert_eq!(status.found, Vec::new());
    assert!(status.binary.is_none());

    let path = PathBuf::from("/opt/kas/claude");
    fixture
        .setup
        .set_found(vec![(path.clone(), BinarySource::UserInstall)]);
    let found = fixture.service.status(&claude).await.expect("found");
    assert_eq!(found.state, ProviderSetupState::Found);
    assert_eq!(found.found, vec![(path.clone(), BinarySource::UserInstall)]);
    assert!(found.binary.is_none());

    let chosen = fixture
        .service
        .use_binary(&claude, path.clone())
        .await
        .expect("use");
    assert_eq!(chosen.state, ProviderSetupState::NeedsSignIn);
    assert_eq!(
        chosen.binary,
        Some((path.clone(), BinarySource::UserInstall))
    );
    assert_eq!(chosen.found, Vec::new());
    let stored = fixture
        .settings
        .provider_binary(&claude)
        .await
        .expect("stored");
    assert_eq!(stored.as_deref(), Some(path.as_path()));

    fixture.setup.set_logged_in(true, Some(sample_account()));
    fixture.setup.set_version(Some("1.2.3".into()));
    let ready = fixture.service.status(&claude).await.expect("ready");
    assert_eq!(ready.state, ProviderSetupState::Ready);
    assert_eq!(ready.auth, Some(AuthMethod::Subscription));
    assert_eq!(ready.version.as_deref(), Some("1.2.3"));
    assert_eq!(
        ready
            .account
            .as_ref()
            .and_then(|account| account.email.as_deref()),
        Some("user@example.com")
    );

    fixture.setup.set_logged_in(false, None);
    fixture.setup.set_problem(Some(kas_app::SetupProblem {
        fix_command: Some("claude auth status".into()),
        ..kas_app::SetupProblem::new("could not read auth status", kas_app::SetupFix::Other)
    }));
    let problem = fixture.service.status(&claude).await.expect("problem");
    assert_eq!(problem.state, ProviderSetupState::Problem);
    assert_eq!(
        problem.problem.as_ref().map(|item| item.message.as_str()),
        Some("could not read auth status")
    );
}

#[tokio::test]
async fn planned_provider_is_rejected() {
    let fixture = fixture();
    let err = fixture
        .service
        .status(&provider("codex"))
        .await
        .expect_err("planned");
    assert!(matches!(err, AppError::Validation(message) if message.contains("not supported yet")));
}

#[tokio::test]
async fn status_all_lists_available_providers_in_catalog_order() {
    let fixture = fixture();
    let statuses = fixture.service.status_all().await.expect("all");
    let ids: Vec<&str> = statuses
        .iter()
        .map(|status| status.provider.as_str())
        .collect();
    assert_eq!(ids, vec!["claude", "cursor"]);
}
