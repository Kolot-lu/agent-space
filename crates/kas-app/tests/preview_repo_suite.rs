//! Runs the generic preview-repo suite on the in-memory fake.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemoryPreviewRepo;
use kas_app::testing::suites::preview_repo;

#[tokio::test]
async fn in_memory_preview_suite() {
    let repo = InMemoryPreviewRepo::new();
    preview_repo::run(&repo, |_, _| async {}).await;
}
