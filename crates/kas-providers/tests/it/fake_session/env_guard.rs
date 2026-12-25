use super::*;

/// A tool call on a `.env` file in the user's checkout is refused at the wire: the user is never
/// asked and the agent gets the reject option.
#[tokio::test]
async fn permission_on_user_env_file_is_refused_without_asking() {
    let connector = crate::common::fake_connector()
        .with_fake_script(script_path("env_permission.json"))
        .expect("script");
    let mut spec = launch_spec();
    spec.protected_env_roots = vec![PathBuf::from("/home/dev/shop")];
    let (session, sink) = start_on(&connector, spec).await;
    session
        .prompt(PromptInput::text("please read env"))
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink, "answered").await;
    assert!(
        has_assistant_text(&events, "answered"),
        "events: {events:?}"
    );
    assert!(sink.permissions.lock().await.is_empty(), "user was asked");
    session.close().await.expect("close");
}

/// The same request outside the user's checkouts still reaches the user.
#[tokio::test]
async fn permission_without_protected_roots_still_asks() {
    let (session, sink, _connector) = start_session("env_permission.json").await;
    session
        .prompt(PromptInput::text("please read env"))
        .await
        .expect("prompt");
    let (request_id, _prompt) = sink.pop_permission().await.expect("permission prompt");
    session
        .answer_permission(request_id, "reject-once")
        .await
        .expect("answer");
    wait_for_text_and_end_turn(&sink, "answered").await;
    session.close().await.expect("close");
}
