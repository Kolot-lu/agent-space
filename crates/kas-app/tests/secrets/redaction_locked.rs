//! Redaction while the vault is still locked: writes that need values wait and land masked,
//! nothing is stored unmasked, and writes that cannot carry a value never wait.

use super::support::{Fx, fixture, new_secret, secret_value};
use kas_app::ports::{EventLog, SecretStore};
use kas_app::testing::{InMemoryEventLog, LockedSecretStore, sample_worker};
use kas_app::{RedactingEventLog, SecretRedaction};
use kas_domain::{AgentEventKind, AgentId, SecretScope, SleepReason};
use std::sync::Arc;
use std::time::Duration;
use time::OffsetDateTime;

const VALUE: &str = "fake-locked-vault-value";

struct Locked {
    vault: Arc<LockedSecretStore>,
    inner: Arc<InMemoryEventLog>,
    log: Arc<RedactingEventLog>,
    agent: AgentId,
}

/// Redaction over a locked view of the fixture's vault, plus an event log and an agent.
async fn locked(fx: &Fx) -> Locked {
    let vault = Arc::new(LockedSecretStore::over(
        Arc::clone(&fx.store) as Arc<dyn SecretStore>
    ));
    let redaction = SecretRedaction::new(
        Arc::clone(&fx.secrets) as Arc<dyn kas_app::SecretRepo>,
        Arc::clone(&vault) as Arc<dyn SecretStore>,
        Arc::clone(&fx.deps.agents),
    );
    let inner = Arc::new(InMemoryEventLog::new());
    let log = Arc::new(RedactingEventLog::new(
        Arc::clone(&inner) as Arc<dyn EventLog>,
        redaction,
    ));
    let agent = AgentId::from_uuid(fx.deps.ids.next_uuid());
    fx.deps
        .agents
        .save(&sample_worker(agent, fx.project, "hand"))
        .await
        .expect("agent");
    Locked {
        vault,
        inner,
        log,
        agent,
    }
}

async fn plant(fx: &Fx) {
    fx.service
        .create(
            fx.project,
            new_secret(SecretScope::Project, "default", "LOCKED_TOKEN"),
            secret_value(VALUE),
        )
        .await
        .expect("create");
}

fn said(text: &str) -> AgentEventKind {
    AgentEventKind::AssistantText {
        text: text.to_owned(),
    }
}

async fn stored(locked: &Locked) -> Vec<AgentEventKind> {
    locked
        .inner
        .tail(locked.agent, 0, 50)
        .await
        .expect("tail")
        .into_iter()
        .map(|event| event.kind)
        .collect()
}

#[tokio::test]
async fn text_waits_for_the_vault_and_is_stored_masked() {
    let fx = fixture().await;
    plant(&fx).await;
    let locked = locked(&fx).await;
    let write = {
        let log = Arc::clone(&locked.log);
        let agent = locked.agent;
        tokio::spawn(async move {
            log.append(
                agent,
                OffsetDateTime::now_utc(),
                said(&format!("key {VALUE}")),
            )
            .await
        })
    };
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!write.is_finished(), "waits for the vault");
    assert!(stored(&locked).await.is_empty(), "nothing stored unmasked");

    locked.vault.answer();
    let event = tokio::time::timeout(Duration::from_secs(5), write)
        .await
        .expect("written once the vault opens")
        .expect("task")
        .expect("append");
    let text = format!("{:?}", event.kind);
    assert!(!text.contains(VALUE), "masked: {text}");
    assert!(!format!("{:?}", stored(&locked).await).contains(VALUE));
    assert_eq!(locked.vault.unlock_calls(), 1);
}

#[tokio::test]
async fn events_without_text_never_wait() {
    let fx = fixture().await;
    plant(&fx).await;
    let locked = locked(&fx).await;
    let closed = AgentEventKind::SessionClosed {
        reason: SleepReason::DaemonRestart,
    };
    tokio::time::timeout(
        Duration::from_secs(2),
        locked
            .log
            .append(locked.agent, OffsetDateTime::now_utc(), closed.clone()),
    )
    .await
    .expect("does not wait")
    .expect("append");
    assert_eq!(stored(&locked).await, vec![closed]);
    assert_eq!(locked.vault.unlock_calls(), 0);
}

#[tokio::test]
async fn projects_without_values_never_wait() {
    let fx = fixture().await;
    let locked = locked(&fx).await;
    tokio::time::timeout(
        Duration::from_secs(2),
        locked
            .log
            .append(locked.agent, OffsetDateTime::now_utc(), said("plain text")),
    )
    .await
    .expect("does not wait")
    .expect("append");
    assert_eq!(stored(&locked).await, vec![said("plain text")]);
    assert_eq!(locked.vault.unlock_calls(), 0);
}
