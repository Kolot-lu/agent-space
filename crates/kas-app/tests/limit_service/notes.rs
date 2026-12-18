use super::support::{fixture, hit, inbox_bodies, now, seed_waiting};
use kas_domain::{AgentKind, LimitKind};
use time::Duration as TimeDuration;

#[tokio::test]
async fn start_note_with_reset_time() {
    let fx = fixture().await;
    let coord = seed_waiting(&fx, "coord", AgentKind::Coordinator, None).await;
    let worker = seed_waiting(&fx, "alice", AgentKind::Worker, None).await;
    let resets = now(&fx); // 12:00 UTC from fixture
    // Re-apply waiting with known reset for status; hit drives the note.
    hit(&fx, &worker, LimitKind::Window5h, Some(resets)).await;
    // First hit creates timer + note; coordinator must exist for delivery.
    let _ = coord;
    let bodies = inbox_bodies(&fx, coord.id()).await;
    assert_eq!(bodies.len(), 1);
    assert_eq!(
        bodies[0],
        "Claude limit reached (5-hour window) · resumes at 12:00\nalice"
    );
}

#[tokio::test]
async fn start_note_checking_again_in_five_min() {
    let fx = fixture().await;
    let coord = seed_waiting(&fx, "coord", AgentKind::Coordinator, None).await;
    let worker = seed_waiting(&fx, "bob", AgentKind::Worker, None).await;
    hit(&fx, &worker, LimitKind::Unknown, None).await;
    let bodies = inbox_bodies(&fx, coord.id()).await;
    assert_eq!(
        bodies[0],
        "Claude limit reached (usage limit) · checking again in 5 min\nbob"
    );
    let _ = TimeDuration::minutes(5);
}
