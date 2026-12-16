use super::*;

#[tokio::test]
async fn set_permission_mode_returns_while_set_config_hangs() {
    let (session, sink, _log) = start_logged_fake("claude", "haiku", "hang-set-config.json").await;
    session
        .prompt(PromptInput {
            text: "please edit the file".into(),
        })
        .await
        .expect("prompt");
    let (request_id, _prompt) = sink.pop_permission().await.expect("permission");

    let started = tokio::time::Instant::now();
    session
        .set_permission_mode(PermissionMode::Auto)
        .await
        .expect("set mode");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "set_permission_mode must not wait on a hung set_config_option"
    );

    session
        .answer_permission(request_id, "allow-once")
        .await
        .expect("answer while set_config is hung");
    let events = wait_for_text_and_end_turn(&sink, "done").await;
    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    session.close().await.expect("close");
}
