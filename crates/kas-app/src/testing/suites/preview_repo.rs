//! Behaviour suite for [`PreviewRepo`].

use crate::ports::{PreviewRepo, ScreenshotLink};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{AgentId, AttachmentId};
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic preview-repo checks against `repo`.
///
/// `prepare` makes the agent and the attachment exist (the SQLite store enforces both keys); it is
/// called once per id before the id is linked.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run<P, F>(repo: &dyn PreviewRepo, mut prepare: P)
where
    P: FnMut(AgentId, AttachmentId) -> F,
    F: std::future::Future<Output = ()>,
{
    let start = OffsetDateTime::UNIX_EPOCH;
    let agent = AgentId::from_uuid(Uuid::from_u128(31));
    let other = AgentId::from_uuid(Uuid::from_u128(32));
    let shots: Vec<AttachmentId> = (1..=3)
        .map(|n| AttachmentId::from_uuid(Uuid::from_u128(40 + n)))
        .collect();
    let foreign = AttachmentId::from_uuid(Uuid::from_u128(50));
    for id in shots.iter().copied() {
        prepare(agent, id).await;
    }
    prepare(other, foreign).await;

    assert!(matches!(
        unwrap_ok(repo.list_screenshots(agent, 10).await),
        Some(list) if list.is_empty()
    ));
    for (n, id) in [(2_u64, shots[1]), (3, shots[2]), (1, shots[0])] {
        let at = start + Duration::from_secs(n * 10);
        assert!(repo.save_screenshot(&link(id, agent, at)).await.is_ok());
    }
    assert!(
        repo.save_screenshot(&link(foreign, other, start))
            .await
            .is_ok()
    );

    let listed = unwrap_ok(repo.list_screenshots(agent, 10).await).unwrap_or_default();
    assert_eq!(listed, vec![shots[2], shots[1], shots[0]], "newest first");
    let limited = unwrap_ok(repo.list_screenshots(agent, 2).await).unwrap_or_default();
    assert_eq!(limited, vec![shots[2], shots[1]]);
    let theirs = unwrap_ok(repo.list_screenshots(other, 10).await).unwrap_or_default();
    assert_eq!(theirs, vec![foreign]);

    let later = start + Duration::from_secs(99);
    assert!(
        repo.save_screenshot(&link(shots[0], agent, later))
            .await
            .is_ok()
    );
    let bumped = unwrap_ok(repo.list_screenshots(agent, 10).await).unwrap_or_default();
    assert_eq!(bumped, vec![shots[0], shots[2], shots[1]], "save replaces");

    assert!(matches!(unwrap_ok(repo.browser_path().await), Some(None)));
    assert!(
        repo.set_browser_path(Some("/opt/chrome".into()))
            .await
            .is_ok()
    );
    assert_eq!(
        unwrap_ok(repo.browser_path().await),
        Some(Some("/opt/chrome".to_owned()))
    );
    assert!(repo.set_browser_path(None).await.is_ok());
    assert!(matches!(unwrap_ok(repo.browser_path().await), Some(None)));
}

fn link(attachment: AttachmentId, agent: AgentId, created_at: OffsetDateTime) -> ScreenshotLink {
    ScreenshotLink {
        attachment,
        agent,
        port: 5173,
        path: "/".into(),
        created_at,
    }
}
