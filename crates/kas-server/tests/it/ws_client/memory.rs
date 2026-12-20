//! `/ui` memory status and semantic-search switch.

use super::*;
use kas_protocol::EmbedderState;
use std::time::Duration;

#[tokio::test]
async fn set_semantic_search_persists_and_memory_status_reflects_it() {
    let (mut ws, harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project_id =
        create_project(&mut ws, "Memory", git.path().to_string_lossy().into_owned()).await;

    send_request(
        &mut ws,
        RequestId(2),
        Command::MemoryStatus {
            project_id: project_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemoryStatus { status },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected MemoryStatus");
    };
    assert_eq!(status.embedder, EmbedderState::Disabled);

    let status = enable_semantic_search(&mut ws, RequestId(3)).await;
    assert!(status.enabled);
    assert_eq!(status.embedder, EmbedderState::Ready);
    let saved: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&harness.semantic_settings).expect("settings"),
    )
    .expect("json");
    assert_eq!(saved["semantic_search"], true);

    send_request(&mut ws, RequestId(4), Command::MemoryStatus { project_id }).await;
    let Outcome::Success {
        output: CommandOutput::MemoryStatus { status },
    } = expect_success(&mut ws, RequestId(4)).await
    else {
        panic!("expected MemoryStatus");
    };
    assert_eq!(status.embedder, EmbedderState::Ready);
}

#[tokio::test]
async fn get_semantic_search_returns_model_info_and_set_publishes_the_event() {
    let (mut ws, harness) = connect_welcomed("secret").await;

    send_request(&mut ws, RequestId(2), Command::GetSemanticSearch).await;
    let Outcome::Success {
        output: CommandOutput::SemanticSearch { status },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected SemanticSearch");
    };
    assert!(!status.enabled);
    assert_eq!(status.embedder, EmbedderState::Disabled);
    assert_eq!(status.model.name, "EmbeddingGemma 300M");
    assert_eq!(status.model.download_bytes, 1_256_483_589);
    assert!(status.model.location.contains("models"));
    assert!(std::path::Path::new(&status.model.location).is_absolute());
    assert_eq!(status.model.disk_free_bytes, 1);

    send_request(
        &mut ws,
        RequestId(3),
        Command::SetSemanticSearch { enabled: true },
    )
    .await;
    let mut saw_response = false;
    let mut saw_event = false;
    for _ in 0..20 {
        match recv_server_timeout(&mut ws, Duration::from_secs(2)).await {
            Some(ServerMessage::Response {
                id: RequestId(3),
                outcome:
                    Outcome::Success {
                        output: CommandOutput::SemanticSearch { status },
                    },
            }) => {
                assert!(status.enabled);
                assert_eq!(status.embedder, EmbedderState::Ready);
                saw_response = true;
            }
            Some(ServerMessage::Event {
                event: Event::SemanticSearchChanged { status },
            }) => {
                assert!(status.enabled);
                assert_eq!(status.embedder, EmbedderState::Ready);
                saw_event = true;
            }
            Some(_) => {}
            None => break,
        }
        if saw_response && saw_event {
            break;
        }
    }
    assert!(saw_response, "expected SemanticSearch response");
    assert!(saw_event, "expected semantic_search_changed");

    harness
        .memory_fakes
        .embedder
        .set_status(kas_app::ports::EmbedderStatus::Failed {
            reason: "download failed".into(),
        });
    let status = enable_semantic_search(&mut ws, RequestId(4)).await;
    assert!(status.enabled);
    assert_eq!(status.embedder, EmbedderState::Ready);
}

async fn enable_semantic_search(
    ws: &mut kas_server::testing::WsStream,
    id: RequestId,
) -> kas_protocol::SemanticSearchStatus {
    send_request(ws, id, Command::SetSemanticSearch { enabled: true }).await;
    let Outcome::Success {
        output: CommandOutput::SemanticSearch { status },
    } = expect_success(ws, id).await
    else {
        panic!("expected SemanticSearch");
    };
    status
}
