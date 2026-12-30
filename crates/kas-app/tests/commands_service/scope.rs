//! Foreign command ids look missing; run refuses an agent from another project.

use super::support::{
    await_status, extra_project, fixture, long_script, quick_script, seed_idle_agent,
};
use kas_app::{ProjectScope, RunCommandRequest};
use kas_domain::{CommandClass, CommandId, CommandStatus, Killer, WaitMode};
use uuid::Uuid;

#[path = "../support/same_missing.rs"]
mod same_missing;
use same_missing::hide_pair;

fn detached(
    project: kas_domain::ProjectId,
    argv: Vec<String>,
    class: CommandClass,
) -> RunCommandRequest {
    RunCommandRequest {
        project,
        agent: None,
        argv,
        cwd: None,
        class: Some(class),
        wait: WaitMode::Detached,
        env: Vec::new(),
        secrets: kas_app::ResolvedSecrets::empty(),
        task: None,
        description: None,
    }
}

#[tokio::test]
async fn command_ops_hide_foreign_runs_as_missing() {
    let fx = fixture().await;
    let (other, _root) = extra_project(&fx, "other-cmd").await;
    fx.runner.push_script(long_script(9));
    let foreign = fx
        .service
        .run(detached(
            other,
            vec!["sleep".into(), "9".into()],
            CommandClass::Other,
        ))
        .await
        .expect("foreign run");
    await_status(&fx.service, foreign.id(), |s| {
        matches!(s, CommandStatus::Running { .. })
    })
    .await;
    let missing = CommandId::from_uuid(Uuid::from_u128(0x99));
    let scope = ProjectScope::Project(fx.project_id);
    hide_pair(
        &fx.service.get(scope, foreign.id()).unwrap_err(),
        &fx.service.get(scope, missing).unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.service.output(scope, foreign.id(), 8).unwrap_err(),
        &fx.service.output(scope, missing, 8).unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.service
            .kill(scope, foreign.id(), Killer::User, "no".into())
            .await
            .unwrap_err(),
        &fx.service
            .kill(scope, missing, Killer::User, "no".into())
            .await
            .unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.service
            .cancel(scope, foreign.id(), Killer::User)
            .unwrap_err(),
        &fx.service.cancel(scope, missing, Killer::User).unwrap_err(),
        foreign.id(),
        missing,
    );
    hide_pair(
        &fx.service.move_to_front(scope, foreign.id()).unwrap_err(),
        &fx.service.move_to_front(scope, missing).unwrap_err(),
        foreign.id(),
        missing,
    );
    let still = fx
        .service
        .get(ProjectScope::Owner, foreign.id())
        .expect("owner");
    assert!(matches!(still.status(), CommandStatus::Running { .. }));
}

#[tokio::test]
async fn run_hides_agent_from_another_project() {
    let fx = fixture().await;
    let _own = seed_idle_agent(&fx, "own").await;
    let (other, _root) = extra_project(&fx, "agent-other").await;
    let id = kas_domain::AgentId::from_uuid(fx.deps.ids.next_uuid());
    let mut foreign = kas_app::testing::sample_worker(id, other, "foreign-cmd");
    foreign.apply(kas_domain::AgentCommand::Start).unwrap();
    foreign
        .apply(kas_domain::AgentCommand::SessionReady)
        .unwrap();
    fx.deps.agents.save(&foreign).await.unwrap();
    fx.runner.push_script(quick_script(vec!["ok"], 0));
    let missing = kas_domain::AgentId::from_uuid(Uuid::from_u128(0x96));
    let mut foreign_req = detached(fx.project_id, vec!["echo".into()], CommandClass::Other);
    foreign_req.agent = Some(foreign.id());
    let mut missing_req = detached(fx.project_id, vec!["echo".into()], CommandClass::Other);
    missing_req.agent = Some(missing);
    hide_pair(
        &fx.service.run(foreign_req).await.unwrap_err(),
        &fx.service.run(missing_req).await.unwrap_err(),
        foreign.id(),
        missing,
    );
}
