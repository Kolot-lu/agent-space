//! Runs the generic account-usage suite on the in-memory fake.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_app::testing::InMemoryAccountUsageRepo;
use kas_app::testing::suites::account_usage;

#[tokio::test]
async fn in_memory_account_usage_suite() {
    let repo = InMemoryAccountUsageRepo::new();
    account_usage::run(&repo).await;
}
