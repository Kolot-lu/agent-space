//! `get_agent_output` reads a streamed answer as one event, however many chunks it came in.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, fixture};
use crate::common::http::call_coord_tool;
use kas_domain::{AgentEventKind, StopReason};

async fn append(fx: &Fixture, kind: AgentEventKind) {
    let now = fx.app.deps().clock.now();
    fx.app
        .deps()
        .event_log
        .append(fx.worker_id, now, kind)
        .await
        .expect("append");
}

async fn stream(fx: &Fixture, text: &str) {
    for word in text.split_inclusive(' ') {
        append(fx, AgentEventKind::AssistantText { text: word.into() }).await;
    }
}

async fn output(fx: &Fixture, last_n: u32) -> String {
    call_coord_tool(
        fx,
        "get_agent_output",
        &format!(r#"{{"agent":"{}","last_n":{last_n}}}"#, fx.worker_id),
    )
    .await
}

#[tokio::test]
async fn a_streamed_answer_is_one_line() {
    let fx = fixture("kas-mcp-agent-output-one").await;
    let answer = "Word by word this answer arrives. ".repeat(50);
    stream(&fx, &answer).await;
    append(
        &fx,
        AgentEventKind::TurnFinished {
            stop_reason: StopReason::EndTurn,
        },
    )
    .await;

    let text = output(&fx, 50).await;

    let replies: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(" assistant "))
        .collect();
    assert_eq!(replies.len(), 1, "{text}");
    assert!(
        replies[0].contains(answer.trim_end()),
        "whole answer: {text}"
    );
    assert!(
        text.lines().last().expect("last").contains("turn_finished"),
        "{text}"
    );
    assert!(text.lines().count() <= 3, "{text}");
}

#[tokio::test]
async fn last_n_counts_whole_events_not_chunks() {
    let fx = fixture("kas-mcp-agent-output-count").await;
    append(&fx, AgentEventKind::Started).await;
    stream(&fx, &"first reply words ".repeat(100)).await;
    append(
        &fx,
        AgentEventKind::TurnFinished {
            stop_reason: StopReason::EndTurn,
        },
    )
    .await;
    stream(&fx, &"second reply words ".repeat(100)).await;

    let text = output(&fx, 4).await;

    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[1].contains("assistant first reply"), "{text}");
    assert!(lines[2].contains("turn_finished"), "{text}");
    assert!(lines[3].contains("assistant second reply"), "{text}");
}

#[tokio::test]
async fn list_agents_says_unknown_until_tokens_are_reported() {
    let fx = fixture("kas-mcp-agent-tokens").await;

    let before = call_coord_tool(&fx, "list_agents", "{}").await;
    assert!(before.contains("tokens=unknown"), "{before}");
    assert!(!before.contains("tokens=0"), "{before}");

    let agents = fx.app.deps().agents.as_ref();
    let mut agent = agents
        .get(fx.worker_id)
        .await
        .expect("get")
        .expect("worker");
    agent.record_usage(kas_domain::TokenUsage {
        input: 40,
        output: 2,
        cache_read: 0,
        cache_write: 0,
    });
    agents.save(&agent).await.expect("save");

    let after = call_coord_tool(&fx, "list_agents", "{}").await;
    assert!(after.contains("tokens=42"), "{after}");
}
