//! Foreign report ids look missing.

use super::fixture;
use kas_app::testing::{create_titled_task, save_named_agent};
use kas_domain::{AgentId, AgentKind, TaskId};
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use kas_app::ProjectScope;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn last_for_agent_and_list_reports_hide_foreign_ids() {
    let fx = fixture(true).await;
    let (_git, other) = other_project(&fx.deps, "OtherReports").await;
    let foreign_agent = save_named_agent(&fx.deps, other.id(), "away", AgentKind::Worker).await;
    let foreign_task = create_titled_task(&fx.tasks, other.id(), "Away").await;
    let missing_agent = AgentId::from_uuid(Uuid::from_u128(0x99));
    let missing_task = TaskId::from_uuid(Uuid::from_u128(0x98));
    let scope = ProjectScope::Project(fx.project);
    hide_pair(
        &fx.service
            .last_for_agent(scope, foreign_agent)
            .await
            .unwrap_err(),
        &fx.service
            .last_for_agent(scope, missing_agent)
            .await
            .unwrap_err(),
        foreign_agent,
        missing_agent,
    );
    hide_pair(
        &fx.service
            .list_reports(fx.project, Some(foreign_task.id()), 8)
            .await
            .unwrap_err(),
        &fx.service
            .list_reports(fx.project, Some(missing_task), 8)
            .await
            .unwrap_err(),
        foreign_task.id(),
        missing_task,
    );
}
