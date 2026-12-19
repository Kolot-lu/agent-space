//! Assertion helpers for provider setup WS tests.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use kas_protocol::{
    Command, CommandOutput, Event, Outcome, RequestId, SensitiveString, ServerMessage,
};
use kas_server::testing::{WsStream, send_request};
use std::time::Duration;

const API_KEY: &str = "placeholder-api-key";

pub(crate) async fn assert_available_providers(ws: &mut WsStream) {
    send_request(ws, RequestId(1), Command::ProviderStatuses).await;
    let statuses = match kas_server::testing::expect_success(ws, RequestId(1)).await {
        Outcome::Success {
            output: CommandOutput::ProviderStatuses { statuses },
        } => statuses,
        other => panic!("expected statuses, got {other:?}"),
    };
    let ids: Vec<_> = statuses
        .iter()
        .map(|status| status.provider.as_str())
        .collect();
    assert_eq!(ids, ["claude", "cursor"]);
}

pub(crate) async fn assert_key_is_not_on_the_wire(ws: &mut WsStream) {
    send_request(
        ws,
        RequestId(2),
        Command::ProviderSetApiKey {
            provider: "claude".into(),
            key: SensitiveString::new(API_KEY),
        },
    )
    .await;
    let mut saw_event = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline && !(saw_event && saw_response) {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ws, Duration::from_millis(500)).await
        else {
            break;
        };
        let rendered = serde_json::to_string(&message).expect("json");
        assert!(
            !rendered.contains(API_KEY),
            "wire frame must not contain the API key"
        );
        match message {
            ServerMessage::Event {
                event: Event::ProviderStateChanged { .. },
            } => saw_event = true,
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(2));
                assert!(matches!(
                    outcome,
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { .. }
                    }
                ));
                saw_response = true;
            }
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_event, "provider_state_changed was not delivered");
    assert!(saw_response, "set api key response was not delivered");
}

pub(crate) async fn expect_install_progress_and_ready(ws: &mut WsStream) {
    let mut saw_progress = false;
    let mut saw_ready_state = false;
    let mut saw_response = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline
        && !(saw_progress && saw_ready_state && saw_response)
    {
        let Some(message) =
            kas_server::testing::recv_server_timeout(ws, Duration::from_millis(500)).await
        else {
            break;
        };
        match message {
            ServerMessage::Event {
                event: Event::ProviderInstallProgress { .. },
            } => saw_progress = true,
            ServerMessage::Event {
                event: Event::ProviderStateChanged { status },
            } if status.state != kas_protocol::ProviderSetupState::Installing => {
                saw_ready_state = true;
            }
            ServerMessage::Response { id, outcome } => {
                assert_eq!(id, RequestId(1));
                assert!(matches!(
                    outcome,
                    Outcome::Success {
                        output: CommandOutput::ProviderStatus { .. }
                    }
                ));
                saw_response = true;
            }
            ServerMessage::Event {
                event: Event::ProviderStateChanged { .. },
            } => {}
            other => panic!("unexpected frame {other:?}"),
        }
    }
    assert!(saw_progress, "expected provider_install_progress");
    assert!(
        saw_ready_state,
        "expected provider_state_changed after install"
    );
    assert!(saw_response, "expected install response");
}
