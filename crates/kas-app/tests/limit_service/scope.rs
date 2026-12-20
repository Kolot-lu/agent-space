//! Foreign agent ids look missing on `resume_now`.

use super::support::{fixture, seed_waiting};
use kas_app::ProjectScope;
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, AgentWorkspace, PermissionMode, RoleName,
};
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::{hide_pair, other_project};

#[tokio::test]
async fn resume_now_hides_foreign_agent_as_missing() {
    let fx = fixture().await;
    let (_git, other) = other_project(&fx.deps, "OtherLimits").await;
    let id = AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut foreign = Agent::new(
        id,
        other.id(),
        AgentName::new("away").unwrap(),
        RoleName::new("core").unwrap(),
        AgentKind::Worker,
        kas_app::testing::sample_model(),
        PermissionMode::Manual,
    );
    foreign.set_workspace(AgentWorkspace::InPlace {
        cwd: other.root().to_path_buf(),
    });
    foreign.apply(AgentCommand::Start).unwrap();
    fx.deps.agents.save(&foreign).await.unwrap();
    let missing = AgentId::from_uuid(Uuid::from_u128(0x99));
    hide_pair(
        &fx.limits
            .resume_now(ProjectScope::Project(fx.project.id()), foreign.id())
            .await
            .unwrap_err(),
        &fx.limits
            .resume_now(ProjectScope::Project(fx.project.id()), missing)
            .await
            .unwrap_err(),
        foreign.id(),
        missing,
    );
    let _own = seed_waiting(&fx, "own-wait", AgentKind::Worker, None).await;
}
