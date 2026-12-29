use super::*;

async fn start_error(script: &str) -> String {
    let connector = crate::common::fake_connector()
        .with_fake_script(script_path(script))
        .expect("script");
    let sink = RecordingSink::new();
    connector
        .start(launch_spec(), sink as Arc<dyn EventSink>)
        .await
        .err()
        .map(|err| err.to_string())
        .expect("the session must not start")
}

#[tokio::test]
async fn a_refused_session_says_why() {
    let message = start_error("refuse-trust.json").await;
    assert!(
        message.contains("session/new failed") && message.contains("Workspace Trust Required"),
        "{message}"
    );
    assert!(!message.contains("ended before ready"), "{message}");
}

#[tokio::test]
async fn a_refused_initialize_says_why() {
    let message = start_error("refuse-initialize.json").await;
    assert!(
        message.contains("Unsupported protocol version"),
        "{message}"
    );
    assert!(!message.contains("ended before ready"), "{message}");
}
