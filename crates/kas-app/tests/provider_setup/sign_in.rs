use super::*;

#[tokio::test]
async fn sign_in_reaches_ready_when_probe_flips() {
    let fixture = fixture();
    let claude = provider("claude");
    let _ = choose_binary(&fixture, &claude).await;
    let started = fixture.service.sign_in(&claude).await.expect("sign in");
    assert_eq!(started.state, ProviderSetupState::SigningIn);
    assert_eq!(
        started.sign_in,
        Some(SignInProgress {
            login_url: Some("https://cursor.com/loginDeepControl?challenge=PLACEHOLDER".into()),
        })
    );
    assert_eq!(
        fixture.opener.opened(),
        vec!["https://cursor.com/loginDeepControl?challenge=PLACEHOLDER".to_owned()]
    );
    fixture.setup.set_logged_in(true, Some(sample_account()));
    let ready = wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::Ready
    })
    .await;
    assert_eq!(ready.state, ProviderSetupState::Ready);
    assert!(ready.sign_in.is_none());
}

#[tokio::test]
async fn cancel_sign_in_restores_previous_state() {
    let fixture = fixture();
    let claude = claude_ready_for_sign_in(&fixture).await;
    fixture.auth.set_start(FakeSignInScript::HangUntilCancel);
    // HangUntilCancel never returns — start_sign_in blocks. Use URL script and cancel after start.
    fixture.auth.set_start(FakeSignInScript::Url(
        "https://claude.ai/oauth/authorize?code=PLACEHOLDER".into(),
    ));
    let started = fixture.service.sign_in(&claude).await.expect("sign in");
    assert_eq!(started.state, ProviderSetupState::SigningIn);
    let cancelled = fixture
        .service
        .cancel_sign_in(&claude)
        .await
        .expect("cancel");
    assert_eq!(cancelled.state, ProviderSetupState::NeedsSignIn);
    let _ = wait_until(&fixture, &claude, |status| {
        status.state != ProviderSetupState::SigningIn
    })
    .await;
}

#[tokio::test]
async fn sign_in_timeout_sets_problem() {
    let fixture = fixture();
    let claude = claude_ready_for_sign_in(&fixture).await;
    fixture.service.sign_in(&claude).await.expect("sign in");
    let status = wait_until(&fixture, &claude, |status| {
        status.state == ProviderSetupState::Problem
    })
    .await;
    assert!(
        status
            .problem
            .as_ref()
            .is_some_and(|problem| problem.message.contains("timed out"))
    );
}

#[tokio::test]
async fn sign_in_rejected_while_installing_and_vice_versa() {
    let fixture = fixture();
    let claude = claude_ready_for_sign_in(&fixture).await;
    arm_slow_install(&fixture, &claude, 400);
    fixture.service.install(&claude).await.expect("install");
    let err = fixture
        .service
        .sign_in(&claude)
        .await
        .expect_err("busy install");
    assert!(matches!(err, AppError::Validation(message) if message.contains("installing")));
    let _ = fixture.service.cancel_install(&claude).await;
    let _ = wait_until(&fixture, &claude, |status| {
        status.state != ProviderSetupState::Installing
    })
    .await;
    fixture.service.sign_in(&claude).await.expect("sign in");
    let err = fixture
        .service
        .install(&claude)
        .await
        .expect_err("busy sign-in");
    assert!(matches!(err, AppError::Validation(message) if message.contains("signing in")));
}

#[tokio::test]
async fn sign_out_clears_key_without_calling_cli() {
    let fixture = fixture();
    let claude = provider("claude");
    let path = choose_binary(&fixture, &claude).await;
    fixture
        .service
        .set_api_key(
            &claude,
            kas_domain::SecretValue::new("placeholder-key").expect("key"),
        )
        .await
        .expect("set key");
    let status = fixture.service.sign_out(&claude).await.expect("sign out");
    assert_eq!(status.state, ProviderSetupState::NeedsSignIn);
    assert!(
        fixture
            .secrets
            .get(&kas_domain::SecretKey::provider_api_key(&claude))
            .expect("get")
            .is_none()
    );
    assert_eq!(fixture.auth.sign_out_everywhere_calls(), Vec::new());
    assert_eq!(
        status.binary.as_ref().map(|(p, _)| p.as_path()),
        Some(path.as_path())
    );
}

#[tokio::test]
async fn sign_out_everywhere_calls_port_and_rereads() {
    let fixture = fixture();
    let claude = provider("claude");
    let path = choose_binary(&fixture, &claude).await;
    fixture.setup.set_logged_in(
        true,
        Some(AccountLabel {
            email: Some("user@example.com".into()),
            plan: None,
        }),
    );
    let before = fixture.service.status(&claude).await.expect("ready");
    assert_eq!(before.state, ProviderSetupState::Ready);
    fixture.setup.set_logged_in(false, None);
    let after = fixture
        .service
        .sign_out_everywhere(&claude)
        .await
        .expect("everywhere");
    assert_eq!(after.state, ProviderSetupState::NeedsSignIn);
    assert_eq!(
        fixture.auth.sign_out_everywhere_calls(),
        vec![("claude".into(), path)]
    );
}

#[tokio::test]
async fn foreign_url_sets_problem_and_never_opens() {
    let fixture = fixture();
    let claude = claude_ready_for_sign_in(&fixture).await;
    fixture
        .auth
        .set_start(FakeSignInScript::Url("https://evil.example/phish".into()));
    let status = fixture.service.sign_in(&claude).await.expect("problem");
    assert_eq!(status.state, ProviderSetupState::Problem);
    assert!(
        status
            .problem
            .as_ref()
            .is_some_and(|problem| problem.message.contains("unexpected sign-in address"))
    );
    assert_eq!(fixture.opener.opened(), Vec::<String>::new());
}
