//! A prompt sent as a reaction to `TurnFinished` (the mailbox does this) is accepted even
//! while the finished turn is still delivering its closing events.

use super::*;
use std::sync::{Mutex as StdMutex, OnceLock};

/// Prompts the session again from a detached task on the first `TurnFinished`, then keeps
/// that emit open for a while, like a sink with slow storage.
struct FollowUpSink {
    events: RecordingSink,
    session: OnceLock<Arc<dyn AgentSession>>,
    result: StdMutex<Option<tokio::sync::oneshot::Sender<AppResult<()>>>>,
}

#[async_trait::async_trait]
impl EventSink for FollowUpSink {
    async fn emit(&self, kind: AgentEventKind) {
        let finished = matches!(kind, AgentEventKind::TurnFinished { .. });
        self.events.emit(kind).await;
        let sender = if finished {
            self.result.lock().expect("lock").take()
        } else {
            None
        };
        if let Some(sender) = sender {
            let session = Arc::clone(self.session.get().expect("session set"));
            tokio::spawn(async move {
                let _ = sender.send(session.prompt(PromptInput::text("hello again")).await);
            });
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    async fn request_permission(
        &self,
        id: PermissionRequestId,
        prompt: PermissionPrompt,
    ) -> AppResult<()> {
        self.events.request_permission(id, prompt).await
    }
}

#[tokio::test]
async fn prompt_sent_on_turn_finished_is_accepted() {
    let connector = AcpConnector::fake(fake_bin())
        .expect("fake connector")
        .with_fake_script(script_path("basic.json"))
        .expect("script");
    let (tx, rx) = tokio::sync::oneshot::channel();
    let sink = Arc::new(FollowUpSink {
        events: RecordingSink::empty(),
        session: OnceLock::new(),
        result: StdMutex::new(Some(tx)),
    });
    let session = connector
        .start(launch_spec(), Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start session");
    assert!(sink.session.set(Arc::clone(&session)).is_ok());
    session
        .prompt(PromptInput::text("say hello please"))
        .await
        .expect("prompt");
    let follow_up = tokio::time::timeout(Duration::from_secs(10), rx)
        .await
        .expect("follow-up prompt sent")
        .expect("result");
    assert!(follow_up.is_ok(), "{follow_up:?}");
    let events = sink
        .events
        .wait_for(
            |events| {
                events
                    .iter()
                    .filter(|event| matches!(event, AgentEventKind::TurnFinished { .. }))
                    .count()
                    == 2
            },
            Duration::from_secs(10),
        )
        .await;
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, AgentEventKind::TurnFinished { .. }))
            .count(),
        2,
        "events: {events:?}"
    );
    session.close().await.expect("close");
}
