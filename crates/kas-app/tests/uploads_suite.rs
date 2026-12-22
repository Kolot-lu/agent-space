//! Runs the generic upload-repo suite on the in-memory fake.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::suites::uploads;
use kas_app::testing::{InMemoryProjectRepo, InMemoryUploadRepo};

#[tokio::test]
async fn in_memory_uploads_suite() {
    let projects = InMemoryProjectRepo::new();
    let repo = InMemoryUploadRepo::new();
    uploads::run(&projects, &repo).await;
}
