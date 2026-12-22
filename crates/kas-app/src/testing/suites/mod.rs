//! Generic behavioural suites shared by fakes and real adapters.

mod helpers;

pub mod account_usage;
pub mod agent_repo;
pub mod attachments;
pub mod autonomy_repo;
pub mod changeset_repo;
pub mod code_map_repo;
pub mod context_snapshot_repo;
pub mod event_log;
pub mod feed_repo;
pub mod folder_scanner;
pub mod identity_undo_repo;
pub mod limit_timers;
pub mod memory_repo;
pub mod merge_queue_repo;
pub mod message_repo;
pub mod model_catalog_repo;
pub mod onboarding_repo;
pub mod output_bytes_repo;
pub mod permission_repo;
pub mod plan_repo;
pub mod project_repo;
pub mod question_repo;
pub mod report_repo;
pub mod review_repo;
pub mod rule_repo;
pub mod search_index;
pub mod secret_repo;
pub mod secret_store;
pub mod settings_repo;
pub mod storage_marks;
pub mod summary_repo;
pub mod task_repo;
pub mod tooling_repo;
pub mod usage_repo;
