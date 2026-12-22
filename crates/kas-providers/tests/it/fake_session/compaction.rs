use super::*;

async fn compacted_count(script: &str, prompt: &str) -> usize {
    let (session, sink, _) = start_session(script).await;
    session
        .prompt(PromptInput::text(prompt))
        .await
        .expect("prompt");
    let events = sink
        .wait_for(
            |events| has_turn_finished(events, StopReason::EndTurn),
            Duration::from_secs(5),
        )
        .await;
    session.close().await.expect("close");
    events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::Compacted))
        .count()
}

#[tokio::test]
async fn completed_compaction_update_emits_one_compacted() {
    assert_eq!(compacted_count("compaction.json", "completed").await, 1);
}

#[tokio::test]
async fn failed_and_cancelled_compactions_emit_nothing() {
    assert_eq!(compacted_count("compaction.json", "unfinished").await, 0);
}

#[tokio::test]
async fn legacy_compact_tool_call_emits_one_compacted() {
    assert_eq!(compacted_count("compaction.json", "legacy").await, 1);
}

#[tokio::test]
async fn connector_reports_compaction_signal_from_profile() {
    let (session, _, connector) = start_session("compaction.json").await;
    assert!(connector.compaction_signal(&ProviderId::new("fake").expect("id")));
    assert!(!connector.compaction_signal(&ProviderId::new("unknown").expect("id")));
    session.close().await.expect("close");
}
