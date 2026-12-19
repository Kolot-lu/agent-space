//! Composed daemon builds project memory over the real store.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::ProjectService;
use kas_app::ports::EmbedderStatus;
use kas_app::testing::monogram_new_project;
use kas_daemon::compose;

#[tokio::test]
async fn compose_builds_memory_with_disabled_embedder() {
    let data = tempfile::tempdir().expect("data dir");
    let composed = compose(crate::common::compose_options(&data, "token"))
        .await
        .expect("compose");
    let root = tempfile::tempdir().expect("project dir");
    let created = ProjectService::new(composed.deps.clone())
        .create(monogram_new_project("Demo", root.path().to_path_buf()))
        .await
        .expect("create project");
    let status = composed
        .memory
        .status(created.id())
        .await
        .expect("memory status");
    assert_eq!(status.embedder, EmbedderStatus::Disabled);
    drop(composed);
}
