use super::*;

#[tokio::test]
async fn fake_session_basic() {
    let (session, sink, _connector) = start_session("basic.json").await;
    assert_eq!(session.session_id(), SessionId::new("sess-1").unwrap());
    session
        .prompt(PromptInput::text("say hello please"))
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink, "hi").await;
    assert!(has_assistant_text(&events, "hi"), "events: {events:?}");
    assert!(
        has_turn_finished(&events, StopReason::EndTurn),
        "events: {events:?}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_permission() {
    let (session, sink, _connector) = start_session("permission.json").await;
    session
        .prompt(PromptInput::text("please edit the file"))
        .await
        .expect("prompt");
    let (request_id, prompt) = sink.pop_permission().await.expect("permission prompt");
    assert_eq!(prompt.tool_title, "Edit");
    assert_eq!(prompt.description, "Write file");
    session
        .answer_permission(request_id, "allow-once")
        .await
        .expect("answer");
    let events = wait_for_text_and_end_turn(&sink, "done").await;
    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    session.close().await.expect("close");
}

#[tokio::test]
async fn cancel_answers_an_open_permission_request_and_ends_the_turn() {
    let (session, sink, _connector) = start_session("permission.json").await;
    session
        .prompt(PromptInput::text("please edit the file"))
        .await
        .expect("prompt");
    let (request_id, _) = sink.pop_permission().await.expect("permission prompt");
    session.cancel().await.expect("cancel");
    let events = sink
        .wait_for(
            |events| has_turn_finished(events, StopReason::Cancelled),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        has_turn_finished(&events, StopReason::Cancelled),
        "expected cancelled finish, events: {events:?}"
    );
    let late = session.answer_permission(request_id, "allow-once").await;
    assert!(late.is_err(), "nothing waits for the answer any more");
    // The session takes the next turn.
    session
        .prompt(PromptInput::text("nothing scripted"))
        .await
        .expect("next prompt");
    session.close().await.expect("close");
}

#[tokio::test]
async fn fake_session_cancel() {
    let (session, sink, _connector) = start_session("cancel.json").await;
    session
        .prompt(PromptInput::text("run a long turn"))
        .await
        .expect("prompt");
    tokio::time::sleep(Duration::from_millis(80)).await;
    session.cancel().await.expect("cancel");
    let events = sink
        .wait_for(
            |events| has_turn_finished(events, StopReason::Cancelled),
            Duration::from_secs(5),
        )
        .await;
    assert!(
        has_turn_finished(&events, StopReason::Cancelled),
        "expected cancelled finish, events: {events:?}"
    );
    session.close().await.expect("close");
}

#[tokio::test]
async fn check_fake_and_unknown() {
    let connector = crate::common::fake_connector();
    let fake = ProviderId::new("fake").unwrap();
    let health = connector.check(&fake).await;
    assert!(health.installed);
    assert_eq!(health.version.as_deref(), Some("fake"));
    assert_eq!(health.logged_in, Some(true));
    let unknown = ProviderId::new("nope").unwrap();
    let missing = connector.check(&unknown).await;
    assert!(!missing.installed);
    assert_ne!(missing.problems.len(), 0);
}
