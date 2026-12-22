//! Generic repo suites on the fakes.

use kas_app::testing::suites::remote_repos;
use kas_app::testing::{FakePairedClientRepo, FakeRemoteAuditRepo};

#[tokio::test]
async fn paired_client_repo_suite() {
    remote_repos::run_clients(&FakePairedClientRepo::new()).await;
}

#[tokio::test]
async fn audit_repo_suite() {
    remote_repos::run_audit(&FakeRemoteAuditRepo::new()).await;
}
