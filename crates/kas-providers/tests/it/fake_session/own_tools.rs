//! KAS's own tools on a CLI whose permission request names no MCP server.

use super::*;

async fn ask(
    provider: &str,
    model: &str,
    script: &str,
) -> (Arc<dyn AgentSession>, Arc<RecordingSink>) {
    let (session, sink, _config_log) = start_logged_fake(provider, model, script).await;
    session
        .prompt(PromptInput::text("send the report"))
        .await
        .expect("prompt");
    (session, sink)
}

#[tokio::test]
async fn an_announced_kas_call_is_allowed_without_asking() {
    let (session, sink) = ask("cursor", "composer-2.5", "announced_own.json").await;

    let events = wait_for_text_and_end_turn(&sink, "done").await;

    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    assert!(sink.pop_permission().await.is_none(), "nothing to ask");
    session.close().await.expect("close");
}

#[tokio::test]
async fn a_server_with_a_similar_name_and_the_same_title_still_asks() {
    let (session, sink) = ask("cursor", "composer-2.5", "announced_other.json").await;

    let (request_id, prompt) = sink.pop_permission().await.expect("permission prompt");

    assert_eq!(prompt.mcp_server.as_deref(), Some("kas-tools"));
    session
        .answer_permission(request_id, "reject-once")
        .await
        .expect("answer");
    session.close().await.expect("close");
}

#[tokio::test]
async fn another_cli_cannot_claim_a_call_through_its_raw_input() {
    let (session, sink) = ask("claude", "haiku", "announced_own.json").await;

    let (request_id, prompt) = sink.pop_permission().await.expect("permission prompt");

    assert_eq!(prompt.mcp_server, None);
    session
        .answer_permission(request_id, "reject-once")
        .await
        .expect("answer");
    session.close().await.expect("close");
}
