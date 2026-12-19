//! Runs the generic attachment suite on the in-memory fake.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::suites::attachments;
use kas_app::testing::{InMemoryAttachmentRepo, InMemoryProjectRepo};

#[tokio::test]
async fn in_memory_attachments_suite() {
    let projects = InMemoryProjectRepo::new();
    let repo = InMemoryAttachmentRepo::new();
    attachments::run(&projects, &repo).await;
}
