//! Behaviour suite for [`PromptQueueRepo`].

use crate::ports::PromptQueueRepo;
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{AgentId, AttachmentId, QueuedPrompt, QueuedPromptId};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn queued(n: u128, agent: AgentId, text: &str, minute: i64) -> Option<QueuedPrompt> {
    unwrap_ok(QueuedPrompt::new(
        QueuedPromptId::from_uuid(Uuid::from_u128(n)),
        agent,
        text.to_owned(),
        vec![AttachmentId::from_uuid(Uuid::from_u128(900 + n))],
        OffsetDateTime::UNIX_EPOCH + Duration::minutes(minute),
    ))
}

/// Runs the generic queued-prompt checks; `prepare` creates the agent rows the store needs.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run<P, F>(repo: &dyn PromptQueueRepo, mut prepare: P)
where
    P: FnMut(AgentId) -> F,
    F: std::future::Future<Output = ()>,
{
    let agent = AgentId::from_uuid(Uuid::from_u128(61));
    let other = AgentId::from_uuid(Uuid::from_u128(62));
    prepare(agent).await;
    prepare(other).await;
    assert!(matches!(unwrap_ok(repo.list(agent).await), Some(list) if list.is_empty()));

    let (Some(late), Some(early), Some(foreign)) = (
        queued(3, agent, "second", 2),
        queued(4, agent, "first", 1),
        queued(5, other, "elsewhere", 0),
    ) else {
        return;
    };
    for prompt in [&late, &early, &foreign] {
        assert!(repo.save(prompt).await.is_ok());
    }
    assert_eq!(
        unwrap_ok(repo.list(agent).await),
        Some(vec![early.clone(), late.clone()])
    );
    assert_eq!(
        unwrap_ok(repo.get(late.id()).await).flatten(),
        Some(late.clone())
    );

    let mut edited = late.clone();
    assert!(edited.set_text("second, edited".to_owned()).is_ok());
    assert!(repo.save(&edited).await.is_ok());
    assert_eq!(
        unwrap_ok(repo.get(late.id()).await).flatten(),
        Some(edited.clone())
    );

    let missing = QueuedPromptId::from_uuid(Uuid::from_u128(99));
    assert!(repo.remove(&[early.id(), missing]).await.is_ok());
    assert_eq!(unwrap_ok(repo.list(agent).await), Some(vec![edited]));
    assert_eq!(unwrap_ok(repo.list(other).await), Some(vec![foreign]));
}
