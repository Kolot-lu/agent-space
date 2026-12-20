//! Worker `ask_coordinator`: filed hits, previous answer, blocking wait.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::common::questions::wait_listed;
use crate::common::fixture::fixture;
use crate::common::http::call_coord_tool;
use crate::common::http::call_worker_tool;
use crate::common::questions::filed_id;
use kas_domain::MemoryKind;
use kas_domain::NewRecord;
use kas_domain::Sender;

#[tokio::test]
async fn non_blocking_ask_files_and_lists_related_hits() {
    let fx = fixture("kas-mcp-questions-related").await;
    fx.app
        .memory()
        .remember(
            fx.project_id,
            Sender::User,
            NewRecord {
                kind: MemoryKind::Fact,
                title: "Indexer write lock".into(),
                body: "The indexer holds a write lock during rebuilds.".into(),
                tags: Vec::new(),
                links: Vec::new(),
            },
        )
        .await
        .expect("remember");
    let filed = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"Who holds the indexer write lock?"}"#,
    )
    .await;
    assert!(filed.contains(" filed"), "{filed}");
    assert!(filed.contains("related memory:"), "{filed}");
    assert!(filed.contains("Indexer"), "{filed}");
}

#[tokio::test]
async fn previous_answer_is_reused() {
    let fx = fixture("kas-mcp-questions-previous").await;
    let first = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"Where is the lock?"}"#,
    )
    .await;
    let id = filed_id(&first);
    let answered = call_coord_tool(
        &fx,
        "answer_question",
        &format!(r#"{{"id":"{id}","answer":"In kas-store."}}"#),
    )
    .await;
    assert!(answered.contains("answered"), "{answered}");
    let reused = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"where is the lock?"}"#,
    )
    .await;
    assert!(
        reused.starts_with(&format!("answer (previous {id}):")),
        "{reused}"
    );
    assert!(reused.contains("In kas-store."), "{reused}");
}

#[tokio::test]
async fn blocking_ask_returns_the_coordinator_answer() {
    let fx = fixture("kas-mcp-questions-blocking").await;
    let ask = call_worker_tool(
        &fx,
        "ask_coordinator",
        r#"{"question":"Which crate owns SQL?","blocking":true}"#,
    );
    let answer = async {
        let listed = wait_listed(&fx, "Which crate owns SQL?").await;
        let id = listed
            .split_whitespace()
            .next()
            .expect("listed id")
            .to_owned();
        let replied = call_coord_tool(
            &fx,
            "answer_question",
            &format!(r#"{{"id":"{id}","answer":"kas-store"}}"#),
        )
        .await;
        assert!(replied.contains("answered"), "{replied}");
    };
    let (asked, ()) = tokio::join!(ask, answer);
    assert_eq!(asked, "answer (coordinator): kas-store");
}
