//! Coordinator question tools: worker refusal, autonomy stop, activity wait line.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::fixture::fixture;
use super::common::http::{call_combined_as_worker, call_coord_tool, call_worker_tool};
use super::common::questions::{filed_id, wait_listed};

#[tokio::test]
async fn worker_token_cannot_answer_a_question() {
    let fx = fixture("kas-mcp-questions-worker").await;
    let filed = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"May I edit store?"}"#,
    )
    .await;
    let id = filed_id(&filed);
    let refused = call_combined_as_worker(
        &fx,
        "answer_question",
        &format!(r#"{{"id":"{id}","answer":"no"}}"#),
    )
    .await;
    let lowered = refused.to_lowercase();
    assert!(
        lowered.contains("coordinator") || lowered.contains("invalid"),
        "{refused}"
    );
}

#[tokio::test]
async fn autonomy_stop_blocks_writes_and_allows_list() {
    let fx = fixture("kas-mcp-questions-autonomy").await;
    let filed = call_worker_tool(&fx, "ask_coordinator", r#"{"question":"Pause writes?"}"#).await;
    let id = filed_id(&filed);
    fx.app
        .autonomy()
        .expect("autonomy")
        .pause(fx.project_id)
        .await
        .expect("pause");
    let stopped = "autonomy stopped (user paused) — ask the user to resume";
    let answer = call_coord_tool(
        &fx,
        "answer_question",
        &format!(r#"{{"id":"{id}","answer":"later"}}"#),
    )
    .await;
    assert_eq!(answer, stopped);
    let escalate = call_coord_tool(&fx, "escalate_question", &format!(r#"{{"id":"{id}"}}"#)).await;
    assert_eq!(escalate, stopped);
    let listed = call_coord_tool(&fx, "list_questions", "{}").await;
    assert!(listed.contains(&id), "{listed}");
    assert!(listed.contains("Pause writes?"), "{listed}");
}

#[tokio::test]
async fn activity_shows_waiting_on_blocking_question() {
    let fx = fixture("kas-mcp-questions-activity").await;
    let ask = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"Waiting for review?","blocking":true}"#,
    );
    let check = async {
        let listed = wait_listed(&fx, "Waiting for review?").await;
        let id = listed
            .lines()
            .find(|line| line.contains("Waiting for review?"))
            .and_then(|line| line.split_whitespace().next())
            .expect("listed id")
            .to_owned();
        let later = call_worker_tool(&fx, "ask_coordinator", r#"{"question":"Later note?"}"#).await;
        assert!(later.contains(" filed"), "{later}");
        let activity = call_coord_tool(
            &fx,
            "get_agent_activity",
            &format!(r#"{{"agent":"{}"}}"#, fx.worker_id),
        )
        .await;
        assert!(
            activity.contains(&format!("waiting on question {id} (open)")),
            "{activity}"
        );
        let replied = call_coord_tool(
            &fx,
            "answer_question",
            &format!(r#"{{"id":"{id}","answer":"yes"}}"#),
        )
        .await;
        assert!(replied.contains("answered"), "{replied}");
    };
    let (asked, ()) = tokio::join!(ask, check);
    assert!(asked.contains("answer (coordinator): yes"), "{asked}");
}
