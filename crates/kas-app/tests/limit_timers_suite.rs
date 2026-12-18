//! Runs the generic limit-timer suite on the in-memory fake.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemoryLimitTimerRepo;
use kas_app::testing::suites::limit_timers;

#[tokio::test]
async fn in_memory_limit_timers_suite() {
    let repo = InMemoryLimitTimerRepo::new();
    limit_timers::run(&repo).await;
}
