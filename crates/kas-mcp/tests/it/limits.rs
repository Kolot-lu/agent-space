//! `resume_agent_now` scoping and `list_agents` waiting-limit status text.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, fixture};
use crate::common::http::call_coord_tool;
use kas_app::testing::{force_waiting_limit, sample_model, write_bare_git_dir};
use kas_app::{NewProject, ProjectScope, ProjectService};
use kas_domain::{
    AgentId, AgentKind, AgentName, AgentStatus, LimitKind, PermissionMode, ProjectIcon,
    ProjectName, RoleName,
};
use time::{Duration, OffsetDateTime};

#[tokio::test]
async fn resume_agent_now_own_project_success() {
    let fx = fixture("kas-mcp-resume-now").await;
    hit_waiting(&fx, fx.worker_id, LimitKind::Unknown, None).await;
    let text = call_coord_tool(
        &fx,
        "resume_agent_now",
        &format!(r#"{{"agent":"{}"}}"#, fx.worker_id),
    )
    .await;
    assert!(
        text.contains("resumed now") && !text.starts_with("error:"),
        "unexpected: {text}"
    );
    let agent = fx
        .agents
        .get(ProjectScope::Owner, fx.worker_id)
        .await
        .expect("get");
    assert!(
        matches!(
            agent.status(),
            AgentStatus::Running | AgentStatus::Idle | AgentStatus::Failed { .. }
        ),
        "got {:?}",
        agent.status()
    );
}

#[tokio::test]
async fn resume_agent_now_other_project_not_found() {
    let fx = fixture("kas-mcp-resume-foreign").await;
    let git = tempfile::tempdir().expect("tempdir");
    write_bare_git_dir(git.path(), "main");
    let other = ProjectService::new(fx.app.deps().clone())
        .create(NewProject {
            name: ProjectName::new("Other").unwrap(),
            root: git.path().to_path_buf(),
            description: None,
            icon: ProjectIcon::Monogram,
        })
        .await
        .expect("create");
    let foreign = fx
        .agents
        .spawn(
            other.id(),
            AgentName::new("foreign").expect("name"),
            RoleName::new("core").expect("role"),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::AcceptEdits,
        )
        .await
        .expect("spawn foreign worker");
    hit_waiting(&fx, foreign.id(), LimitKind::Unknown, None).await;
    let text = call_coord_tool(
        &fx,
        "resume_agent_now",
        &format!(r#"{{"agent":"{}"}}"#, foreign.id()),
    )
    .await;
    assert!(
        text.contains("error:") && text.contains("not found"),
        "unexpected: {text}"
    );
    let _keep = git;
}

#[tokio::test]
async fn list_agents_shows_waiting_limit_times() {
    let fx = fixture("kas-mcp-list-limit-status").await;
    let resets_at = OffsetDateTime::UNIX_EPOCH + Duration::hours(15);
    hit_waiting(&fx, fx.worker_id, LimitKind::Weekly, Some(resets_at)).await;
    let text = call_coord_tool(&fx, "list_agents", "{}").await;
    assert!(
        text.contains("waiting for limit · resumes 15:00"),
        "expected resumes time in: {text}"
    );

    let fx2 = fixture("kas-mcp-list-limit-check").await;
    hit_waiting(&fx2, fx2.worker_id, LimitKind::Unknown, None).await;
    let text2 = call_coord_tool(&fx2, "list_agents", "{}").await;
    assert!(
        text2.contains("waiting for limit · checking again"),
        "expected checking again in: {text2}"
    );
}

async fn hit_waiting(
    fx: &Fixture,
    id: AgentId,
    kind: LimitKind,
    resets_at: Option<OffsetDateTime>,
) {
    force_waiting_limit(fx.app.deps().agents.as_ref(), id, resets_at)
        .await
        .expect("waiting");
    fx.limits
        .on_limit_hit(id, kind, resets_at)
        .await
        .expect("hit");
}
