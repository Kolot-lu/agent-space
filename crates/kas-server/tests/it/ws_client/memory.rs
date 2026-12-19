//! `/ui` memory status and semantic-search switch.

use super::*;
use kas_protocol::EmbedderState;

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

    send_request(
        &mut ws,
        RequestId(3),
        Command::SetSemanticSearch { enabled: true },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::SemanticSearch { status },
    } = expect_success(&mut ws, RequestId(3)).await
    else {
        panic!("expected SemanticSearch");
    };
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
