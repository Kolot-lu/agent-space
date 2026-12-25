//! Runs every port suite against the in-memory fakes.

use kas_app::testing::suites;
use kas_app::testing::{
    FakeContextSnapshotRepo, FakeFolderScanner, FakeModelCatalogRepo, FakePlanRepo, FakeRuleRepo,
    FakeSecretRepo, FakeSettingsRepo, InMemoryAgentRepo, InMemoryAutonomyRepo, InMemoryCodeMapRepo,
    InMemoryEventLog, InMemoryIdentityUndoRepo, InMemoryMemoryRepo, InMemoryMessageRepo,
    InMemoryPermissionRepo, InMemoryProjectRepo, InMemorySearchIndex, InMemorySecretStore,
    InMemoryStorageMarks, InMemorySummaryRepo, InMemoryTaskRepo,
};

#[tokio::test]
async fn project_repo_suite() {
    suites::project_repo::run(&InMemoryProjectRepo::new()).await;
}

#[tokio::test]
async fn agent_repo_suite() {
    suites::agent_repo::run(&InMemoryAgentRepo::new()).await;
}

#[tokio::test]
async fn task_repo_suite() {
    suites::task_repo::run(&InMemoryTaskRepo::new()).await;
}

#[tokio::test]
async fn plan_repo_suite() {
    suites::plan_repo::run(&FakePlanRepo::new()).await;
}

#[tokio::test]
async fn context_snapshot_repo_suite() {
    suites::context_snapshot_repo::run(
        &InMemoryProjectRepo::new(),
        &InMemoryTaskRepo::new(),
        &FakeContextSnapshotRepo::new(),
    )
    .await;
}

#[tokio::test]
async fn rule_repo_suite() {
    let memory = std::sync::Arc::new(InMemoryMemoryRepo::new());
    suites::rule_repo::run(
        &InMemoryProjectRepo::new(),
        memory.as_ref(),
        &FakeRuleRepo::new(memory.clone()),
    )
    .await;
}

#[tokio::test]
async fn message_repo_suite() {
    suites::message_repo::run(&InMemoryMessageRepo::new()).await;
}

#[tokio::test]
async fn permission_repo_suite() {
    suites::permission_repo::run(&InMemoryPermissionRepo::new()).await;
}

#[tokio::test]
async fn event_log_suite() {
    suites::event_log::run(&InMemoryEventLog::new()).await;
}

#[tokio::test]
async fn settings_repo_suite() {
    suites::settings_repo::run(&InMemoryProjectRepo::new(), &FakeSettingsRepo::new()).await;
}

#[tokio::test]
async fn model_catalog_repo_suite() {
    suites::model_catalog_repo::run(&FakeModelCatalogRepo::new()).await;
}

#[test]
fn secret_store_suite() {
    suites::secret_store::run(&InMemorySecretStore::new());
}

#[tokio::test]
async fn secret_repo_suite() {
    suites::secret_repo::run(&InMemoryProjectRepo::new(), &FakeSecretRepo::new()).await;
}

#[tokio::test]
async fn folder_scanner_suite() {
    suites::folder_scanner::run(&FakeFolderScanner::new()).await;
}

#[tokio::test]
async fn identity_undo_repo_suite() {
    suites::identity_undo_repo::run(
        &InMemoryProjectRepo::new(),
        &InMemoryIdentityUndoRepo::new(),
    )
    .await;
}

#[tokio::test]
async fn memory_repo_suite() {
    suites::memory_repo::run(&InMemoryProjectRepo::new(), &InMemoryMemoryRepo::new()).await;
}

#[tokio::test]
async fn code_map_repo_suite() {
    suites::code_map_repo::run(&InMemoryProjectRepo::new(), &InMemoryCodeMapRepo::new()).await;
}

#[tokio::test]
async fn summary_repo_suite() {
    suites::summary_repo::run(&InMemoryProjectRepo::new(), &InMemorySummaryRepo::new()).await;
}

#[tokio::test]
async fn search_index_suite() {
    suites::search_index::run(&InMemoryProjectRepo::new(), &InMemorySearchIndex::new()).await;
}

#[tokio::test]
async fn storage_marks_suite() {
    suites::storage_marks::run(&InMemoryProjectRepo::new(), &InMemoryStorageMarks::new()).await;
}

#[tokio::test]
async fn template_repo_suite() {
    suites::template_repo::run(&kas_app::testing::FakeTemplateRepo::new()).await;
}

#[tokio::test]
async fn notify_prefs_suite() {
    suites::notify_prefs::run(&kas_app::MemoryNotifyPrefs::default()).await;
}

#[tokio::test]
async fn autonomy_repo_suite() {
    suites::autonomy_repo::run(&InMemoryProjectRepo::new(), &InMemoryAutonomyRepo::new()).await;
}

#[tokio::test]
async fn review_repo_suite() {
    suites::review_repo::run(
        &InMemoryProjectRepo::new(),
        &kas_app::testing::InMemoryTaskRepo::new(),
        &kas_app::testing::FakeReviewRepo::new(),
    )
    .await;
}

#[tokio::test]
async fn onboarding_repo_suite() {
    suites::onboarding_repo::run(
        &InMemoryProjectRepo::new(),
        &kas_app::testing::FakeChangesetRepo::new(),
        &kas_app::testing::FakeOnboardingRepo::new(),
    )
    .await;
}

#[tokio::test]
async fn prompt_queue_suite() {
    let repo = kas_app::testing::InMemoryPromptQueueRepo::new();
    suites::prompt_queue::run(&repo, |_| async {}).await;
}
