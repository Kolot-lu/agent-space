//! Provider setup WebSocket: sign-in progress without CLI output.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::support::{UiBind, bind_ui_parts};
use kas_app::testing::{
    FakeConnector, FakeInstallPlanner, FakeProviderAuth, FakeSettingsRepo, FakeSignInScript,
    InMemorySecretStore, RecordingUrlOpener, ScriptedProviderSetup,
};
use kas_app::{InstallPlanner, SettingsRepo};
use kas_domain::ProviderId;
use kas_protocol::{Command, CommandOutput, Event, Outcome, RequestId, ServerMessage};
use kas_server::testing::{recv_server_timeout, send_request};
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn provider_sign_in_emits_signing_in_without_cli_output() {
    let root = tempfile::tempdir().expect("temp");
    let connector = Arc::new(FakeConnector::new());
    connector.register_provider(ProviderId::new("claude").expect("id"), true);
    let settings = Arc::new(FakeSettingsRepo::new());
    let scripted = Arc::new(ScriptedProviderSetup::new());
    let path = root.path().join("claude-bin");
    std::fs::write(&path, b"fake").expect("bin");
    scripted.set_found(vec![(path.clone(), kas_app::BinarySource::UserInstall)]);
    settings
        .save_provider_binary(&ProviderId::new("claude").expect("id"), &path)
        .await
        .expect("save");
    let auth = Arc::new(FakeProviderAuth::new());
    auth.set_start(FakeSignInScript::Url(
        "https://claude.ai/oauth/authorize?code=PLACEHOLDER".into(),
    ));
    let opener = Arc::new(RecordingUrlOpener::new());
    let mut ws = bind_ui_parts(UiBind {
        root: root.path().to_path_buf(),
        connector,
        secrets: Arc::new(InMemorySecretStore::new()),
        settings,
        planner: Arc::new(FakeInstallPlanner::new()) as Arc<dyn InstallPlanner>,
        scripted,
        auth,
        opener,
    })
    .await;
    send_request(
        &mut ws,
        RequestId(1),
        Command::ProviderSignIn {
            provider: "claude".into(),
        },
    )
    .await;
    let mut saw_signing_in = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline && !(saw_signing_in && saw_response) {
        let Some(message) = recv_server_timeout(&mut ws, Duration::from_millis(500)).await else {
            break;
        };
        match message {
            ServerMessage::Event {
                event: Event::ProviderStateChanged { status },
            } => {
                assert_eq!(status.state, kas_protocol::ProviderSetupState::SigningIn);
                assert!(status.sign_in.is_some());
                let debug = format!("{status:?}");
                assert!(
                    !debug.contains("PLACEHOLDER-SECRET") && !debug.contains("auth login output"),
                    "must not leak CLI output: {debug}"
                );
                saw_signing_in = true;
            }
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(1));
                match outcome {
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { status },
                    } => {
                        assert_eq!(status.state, kas_protocol::ProviderSetupState::SigningIn);
                        assert!(status.sign_in.as_ref().is_some_and(|s| {
                            s.login_url.as_deref()
                                == Some("https://claude.ai/oauth/authorize?code=PLACEHOLDER")
                        }));
                        saw_response = true;
                    }
                    other => panic!("expected status, got {other:?}"),
                }
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_signing_in, "expected provider_state_changed signing_in");
    assert!(saw_response, "expected sign-in response");
}
