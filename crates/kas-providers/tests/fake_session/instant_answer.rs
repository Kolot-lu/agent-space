//! A decision made while the sink is still registering the request (as the permission policy
//! does) must reach the waiting agent.

use super::*;
use std::sync::OnceLock;

/// Answers every permission request from inside `request_permission`, like an auto-allow policy.
struct InstantAnswerSink {
    events: RecordingSink,
    session: OnceLock<Arc<dyn AgentSession>>,
}

#[async_trait::async_trait]
impl EventSink for InstantAnswerSink {
    async fn emit(&self, kind: AgentEventKind) {
        self.events.emit(kind).await;
    }

    async fn request_permission(
        &self,
        id: PermissionRequestId,
        _prompt: PermissionPrompt,
    ) -> AppResult<()> {
        let session = self
            .session
            .get()
            .expect("session set before the first prompt");
        session.answer_permission(id, "allow-once").await
    }
}

#[tokio::test]
async fn answer_given_during_registration_reaches_the_agent() {
    let connector = AcpConnector::fake(fake_bin())
        .expect("fake connector")
        .with_fake_script(script_path("permission.json"))
        .expect("script");
    let sink = Arc::new(InstantAnswerSink {
        events: RecordingSink::empty(),
        session: OnceLock::new(),
    });
    let session = connector
        .start(launch_spec(), Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    assert!(sink.session.set(Arc::clone(&session)).is_ok());
    session
        .prompt(PromptInput {
            text: "please edit the file".into(),
        })
        .await
        .expect("prompt");
    let events = wait_for_text_and_end_turn(&sink.events, "done").await;
    assert!(has_assistant_text(&events, "done"), "events: {events:?}");
    session.close().await.expect("close");
}
