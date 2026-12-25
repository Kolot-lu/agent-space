//! `/ui` memory status and semantic-search switch.

use super::*;
use kas_protocol::{EmbedderState, MemoryKind, RecordStatus, SearchKind, Sender as WireSender};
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
    assert_eq!(status.model.name, "EmbeddingGemma 300M (q4)");
    assert_eq!(status.model.download_bytes, 218_727_651);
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

#[tokio::test]
async fn remember_supersede_get_retire_and_search_round_trip() {
    let (mut ws, _harness) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project_id = create_project(
        &mut ws,
        "MemoryRecords",
        git.path().to_string_lossy().into_owned(),
    )
    .await;

    send_request(
        &mut ws,
        RequestId(2),
        Command::RememberMemoryRecord {
            project_id: project_id.clone(),
            kind: MemoryKind::Fact,
            title: "Lock".into(),
            body: "wirelock original body".into(),
            tags: vec!["core".into()],
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemoryRecord { record },
    } = expect_success(&mut ws, RequestId(2)).await
    else {
        panic!("expected MemoryRecord");
    };
    assert_eq!(record.author, WireSender::User);
    assert_eq!(record.history.len(), 1);
    let original_id = record.id.clone();

    send_request(
        &mut ws,
        RequestId(3),
        Command::SupersedeMemoryRecord {
            project_id: project_id.clone(),
            record_id: original_id.clone(),
            body: "wirelock successor body".into(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemoryRecord { record },
    } = expect_success(&mut ws, RequestId(3)).await
    else {
        panic!("expected MemoryRecord");
    };
    assert_eq!(record.body, "wirelock successor body");
    assert_eq!(record.history.len(), 2);
    assert_eq!(record.history[0].id, record.id);
    assert_eq!(record.history[1].id, original_id);
    let successor_id = record.id.clone();

    send_request(
        &mut ws,
        RequestId(4),
        Command::GetMemoryRecord {
            project_id: project_id.clone(),
            record_id: successor_id.clone(),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemoryRecord { record },
    } = expect_success(&mut ws, RequestId(4)).await
    else {
        panic!("expected MemoryRecord");
    };
    assert_eq!(record.history.len(), 2);

    send_request(
        &mut ws,
        RequestId(5),
        Command::RetireMemoryRecord {
            project_id: project_id.clone(),
            record_id: successor_id,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemoryRecord { record },
    } = expect_success(&mut ws, RequestId(5)).await
    else {
        panic!("expected MemoryRecord");
    };
    assert_eq!(record.status, RecordStatus::Retired);

    send_request(
        &mut ws,
        RequestId(6),
        Command::SearchMemory {
            project_id,
            query: "wirelock".into(),
            kinds: vec![SearchKind::Fact],
            limit: Some(10),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::MemorySearch { results },
    } = expect_success(&mut ws, RequestId(6)).await
    else {
        panic!("expected MemorySearch");
    };
    assert!(results.hits.is_empty(), "{:?}", results.hits);
}
