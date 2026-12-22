//! Composed daemon builds project memory over the real store.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ports::EmbedderStatus;

#[tokio::test]
async fn compose_builds_memory_with_disabled_embedder() {
    let (composed, created, _dirs) = crate::common::compose_demo_project().await;
    let status = composed
        .memory
        .status(created.id())
        .await
        .expect("memory status");
    assert_eq!(status.embedder, EmbedderStatus::Disabled);
    drop(composed);
}
