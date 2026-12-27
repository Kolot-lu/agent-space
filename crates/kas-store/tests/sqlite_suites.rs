//! Runs every shared port suite against the SQLite store.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use kas_app::testing::suites;
use kas_app::{ChangesetRepo, ProjectRepo, QuestionRepo};
use kas_domain::test_support::abs_path;
use kas_domain::{Project, ProjectId, ProjectName};
use kas_store::{Store, open_in_memory};
use time::OffsetDateTime;
use uuid::Uuid;

fn memory_store() -> Store {
    open_in_memory().expect("in-memory store opens")
}

#[tokio::test]
async fn project_repo_suite() {
    let store = memory_store();
    suites::project_repo::run(&store.projects()).await;
}

#[tokio::test]
async fn agent_repo_suite() {
    let store = memory_store();
    suites::agent_repo::run(&store.agents()).await;
}

#[tokio::test]
async fn task_repo_suite() {
    let store = memory_store();
    suites::task_repo::run(&store.tasks()).await;
}

#[tokio::test]
async fn message_repo_suite() {
    let store = memory_store();
    suites::message_repo::run(&store.messages()).await;
}

#[tokio::test]
async fn permission_repo_suite() {
    let store = memory_store();
    suites::permission_repo::run(&store.permissions()).await;
}

#[tokio::test]
async fn event_log_suite() {
    let store = memory_store();
    suites::event_log::run(&store.event_log()).await;
}

#[tokio::test]
async fn settings_repo_suite() {
    let store = memory_store();
    suites::settings_repo::run(&store.projects(), &store.settings()).await;
}

#[tokio::test]
async fn model_catalog_repo_suite() {
    let store = memory_store();
    suites::model_catalog_repo::run(&store.model_catalogs()).await;
}

#[tokio::test]
async fn settings_repo_project_delete_cascade() {
    let store = memory_store();
    suites::settings_repo::run_project_delete_cascade(&store.projects(), &store.settings()).await;
}

#[tokio::test]
async fn identity_undo_repo_suite() {
    let store = memory_store();
    suites::identity_undo_repo::run(&store.projects(), &store.identity_undo()).await;
}

#[tokio::test]
async fn limit_timers_repo_suite() {
    let store = memory_store();
    suites::limit_timers::run(&store.limit_timers()).await;
}

#[tokio::test]
async fn attachments_repo_suite() {
    let store = memory_store();
    suites::attachments::run(&store.projects(), &store.attachments()).await;
}

#[tokio::test]
async fn uploads_repo_suite() {
    let store = memory_store();
    suites::uploads::run(&store.projects(), &store.uploads()).await;
}

#[tokio::test]
async fn account_usage_repo_suite() {
    let store = memory_store();
    suites::account_usage::run(&store.account_usage()).await;
}

#[tokio::test]
async fn memory_repo_suite() {
    let store = memory_store();
    suites::memory_repo::run(&store.projects(), &store.memory()).await;
}

#[tokio::test]
async fn code_map_repo_suite() {
    let store = memory_store();
    suites::code_map_repo::run(&store.projects(), &store.code_map()).await;
}

#[tokio::test]
async fn summary_repo_suite() {
    let store = memory_store();
    suites::summary_repo::run(&store.projects(), &store.summaries()).await;
}

#[tokio::test]
async fn search_index_suite() {
    let store = memory_store();
    suites::search_index::run(&store.projects(), &store.search_index()).await;
}

#[tokio::test]
async fn storage_marks_suite() {
    let store = memory_store();
    suites::storage_marks::run(&store.projects(), &store.storage_marks()).await;
}

#[tokio::test]
async fn plan_repo_suite() {
    let store = memory_store();
    seed_plan_projects(&store).await;
    suites::plan_repo::run(&store.plans()).await;
}

#[tokio::test]
async fn rule_repo_suite() {
    let store = memory_store();
    suites::rule_repo::run(&store.projects(), &store.memory(), &store.rules()).await;
}

#[tokio::test]
async fn report_repo_suite() {
    let store = memory_store();
    suites::report_repo::run(&store.projects(), &store.tasks(), &store.reports()).await;
}

#[tokio::test]
async fn feed_repo_suite() {
    let store = memory_store();
    suites::feed_repo::run(&store.projects(), &store.feed()).await;
}

#[tokio::test]
async fn template_repo_suite() {
    let store = memory_store();
    suites::template_repo::run(&store.templates()).await;
}

#[tokio::test]
async fn notify_prefs_suite() {
    let store = memory_store();
    suites::notify_prefs::run(&store.settings()).await;
}

#[tokio::test]
async fn autonomy_repo_suite() {
    let store = memory_store();
    suites::autonomy_repo::run(&store.projects(), &store.autonomy()).await;
}

#[tokio::test]
async fn secret_repo_suite() {
    let store = memory_store();
    suites::secret_repo::run(&store.projects(), &store.secrets()).await;
}

#[tokio::test]
async fn changeset_repo_suite() {
    let store = memory_store();
    suites::changeset_repo::run(&store.projects(), &store.changesets()).await;
}

#[tokio::test]
async fn onboarding_repo_suite() {
    let store = memory_store();
    suites::onboarding_repo::run(&store.projects(), &store.changesets(), &store.onboarding()).await;
}

#[tokio::test]
async fn project_delete_removes_onboarding_findings() {
    let store = memory_store();
    suites::onboarding_repo::run_project_delete(
        &store.projects(),
        &store.changesets(),
        &store.onboarding(),
    )
    .await;
}

#[tokio::test]
async fn project_delete_removes_changesets() {
    let store = memory_store();
    let project = ProjectId::from_uuid(Uuid::from_u128(51));
    let mut entity = Project::new(
        project,
        ProjectName::new("ChgDel").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("changeset-delete")).expect("root");
    store.projects().save(&entity).await.expect("project");
    let sheet = kas_domain::Changeset::new(
        kas_domain::ChangesetId::from_uuid(Uuid::from_u128(61)),
        project,
        kas_domain::ChangeAuthor::User,
        "delete me".into(),
        vec![kas_domain::ChangeKind::StartIndexing],
        &kas_domain::AutonomyPolicy::new_default(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("changeset");
    store.changesets().save(&sheet).await.expect("save");
    store.projects().delete_data(project).await.expect("delete");
    let loaded = store.changesets().get(sheet.id()).await.expect("get");
    assert_eq!(loaded, None);
}

#[tokio::test]
async fn question_repo_suite() {
    let store = memory_store();
    suites::question_repo::run(&store.projects(), &store.questions()).await;
}

#[tokio::test]
async fn tooling_repo_suite() {
    let store = memory_store();
    suites::tooling_repo::run(&store.projects(), &store.tasks(), &store.tooling()).await;
}

#[tokio::test]
async fn usage_repo_suite() {
    let store = memory_store();
    suites::usage_repo::run(&store.projects(), &store.tasks(), &store.usage()).await;
}

#[tokio::test]
async fn output_bytes_repo_suite() {
    let store = memory_store();
    suites::output_bytes_repo::run(&store.projects(), &store.output_bytes()).await;
}

#[tokio::test]
async fn merge_queue_repo_suite() {
    let store = memory_store();
    suites::merge_queue_repo::run(&store.projects(), &store.merge_queue()).await;
}

#[tokio::test]
async fn forge_link_repo_suite() {
    let store = memory_store();
    suites::forge_link_repo::run(&store.projects(), &store.forge_links()).await;
}

#[tokio::test]
async fn review_repo_suite() {
    let store = memory_store();
    suites::review_repo::run(&store.projects(), &store.tasks(), &store.reviews()).await;
}

#[tokio::test]
async fn project_delete_removes_questions() {
    let store = memory_store();
    let project = ProjectId::from_uuid(Uuid::from_u128(71));
    let mut entity = Project::new(
        project,
        ProjectName::new("AskDel").expect("name"),
        OffsetDateTime::UNIX_EPOCH,
    );
    entity.set_root(abs_path("question-delete")).expect("root");
    store.projects().save(&entity).await.expect("project");
    let question = kas_domain::Question::new(
        kas_domain::QuestionId::from_uuid(Uuid::from_u128(91)),
        kas_domain::NewQuestion {
            project,
            task: None,
            asker: kas_domain::AgentId::from_uuid(Uuid::from_u128(73)),
            text: "delete me".into(),
            context: None,
            blocking: false,
        },
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("question");
    store.questions().save(&question).await.expect("save");
    store.projects().delete_data(project).await.expect("delete");
    let loaded = store.questions().get(question.id()).await.expect("get");
    assert_eq!(loaded, None);
}

#[tokio::test]
async fn context_snapshot_repo_suite() {
    let store = memory_store();
    suites::context_snapshot_repo::run(
        &store.projects(),
        &store.tasks(),
        &store.context_snapshots(),
    )
    .await;
}

async fn seed_plan_projects(store: &Store) {
    for (n, name) in [(31, "Plan"), (32, "Other")] {
        let mut project = Project::new(
            ProjectId::from_uuid(Uuid::from_u128(n)),
            ProjectName::new(name).expect("name"),
            OffsetDateTime::UNIX_EPOCH,
        );
        project
            .set_root(abs_path(format!("plan-suite-{n}")))
            .expect("root");
        store.projects().save(&project).await.expect("project");
    }
}

#[tokio::test]
async fn open_twice_keeps_schema() {
    let dir = std::env::temp_dir().join(format!(
        "kas-store-migrate-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("kas.db");
    let store = kas_store::open(&path).expect("first open");
    drop(store);
    let store = kas_store::open(&path).expect("second open");
    suites::project_repo::run(&store.projects()).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn preview_repo_suite() {
    use kas_app::{AgentRepo, AttachmentRepo};
    use kas_domain::Attachment;
    let store = memory_store();
    let project = ProjectId::from_uuid(Uuid::from_u128(1));
    let row = common::sample_project(project, "preview-suite");
    store.projects().save(&row).await.expect("project");
    let agents = store.agents();
    let attachments = store.attachments();
    suites::preview_repo::run(&store.preview(), |agent, attachment| {
        let agents = agents.clone();
        let attachments = attachments.clone();
        async move {
            if agents.get(agent).await.expect("get").is_none() {
                let name = format!("a{}", agent.as_uuid().as_u128());
                let row = common::sample_worker(agent, project, &name);
                agents.save(&row).await.expect("agent");
            }
            let shot = Attachment::new(
                attachment,
                project,
                "shot.png".into(),
                "image/png".into(),
                1,
                format!("{:064x}", attachment.as_uuid().as_u128()),
                OffsetDateTime::UNIX_EPOCH,
            )
            .expect("attachment");
            attachments.save(&shot).await.expect("save attachment");
        }
    })
    .await;
}

#[tokio::test]
async fn command_journal_repo_suite() {
    let store = memory_store();
    suites::command_journal_repo::run(&store.projects(), &store.command_journal()).await;
}
