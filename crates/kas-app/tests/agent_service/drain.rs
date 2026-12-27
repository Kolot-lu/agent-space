use super::*;
use kas_app::{AppError, UPDATE_RESUME_PROMPT};

fn is_update_busy(result: &AppResult<impl std::fmt::Debug>) -> bool {
    matches!(result, Err(AppError::Busy(message)) if message == "update in progress")
}

#[tokio::test]
async fn drain_refuses_new_work_and_lets_the_running_turn_finish() {
    let fx = fixture();
    let (_git, service, running) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    let idle_agent =
        kas_app::testing::spawn_sample_worker(&service, running.project_id(), "idle").await;
    let busy = service.begin_drain().await.unwrap();
    assert_eq!(busy, vec![running.id()]);
    assert!(service.is_draining());
    assert_eq!(service.waiting_for().await.unwrap(), vec![running.id()]);

    let send = service
        .send_input(ProjectScope::Owner, idle_agent.id(), "more".into())
        .await;
    assert!(is_update_busy(&send));
    let spawn = service
        .spawn(
            running.project_id(),
            AgentName::new("late").unwrap(),
            RoleName::new("core").unwrap(),
            AgentKind::Worker,
            sample_model(),
            PermissionMode::Manual,
        )
        .await;
    assert!(is_update_busy(&spawn));

    // The running turn is untouched and finishes normally.
    let mut agent = agent_row(&service, running.id()).await;
    assert_eq!(agent.status(), &AgentStatus::Running);
    agent.apply(AgentCommand::TurnFinished).unwrap();
    fx.deps.agents.save(&agent).await.unwrap();
    assert_eq!(service.waiting_for().await.unwrap().len(), 0);
}

async fn draining_worker() -> (Fixture, tempfile::TempDir, AgentService, Agent) {
    let fx = fixture();
    let (git, service, running) = spawn_worker_prompted(&fx, PermissionMode::Manual, "go").await;
    service.begin_drain().await.unwrap();
    (fx, git, service, running)
}

#[tokio::test]
async fn resume_list_has_busy_and_blocked_agents_and_end_drain_clears_it() {
    let (_fx, _git, service, running) = draining_worker().await;
    let list = service.drain_resume_list().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].agent_id, running.id());
    assert_eq!(Some(&list[0].session_id), running.session_id());

    service.end_drain().await;
    assert!(!service.is_draining());
    assert_eq!(service.drain_resume_list().await.unwrap().len(), 0);
    service
        .send_input(ProjectScope::Owner, running.id(), "again".into())
        .await
        .unwrap();
}

#[tokio::test]
async fn blocked_next_turn_joins_the_resume_list() {
    let fx = fixture();
    let (_git, service, agent) = spawn_manual_worker(&fx).await;
    service.begin_drain().await.unwrap();
    assert_eq!(service.drain_resume_list().await.unwrap().len(), 0);
    let blocked = service
        .send_input(ProjectScope::Owner, agent.id(), "next".into())
        .await;
    assert!(is_update_busy(&blocked));
    let list = service.drain_resume_list().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].agent_id, agent.id());
}

#[tokio::test]
async fn pause_all_still_works_while_draining() {
    let (_fx, _git, service, running) = draining_worker().await;
    let paused = service.pause_all().await;
    assert_eq!(paused.paused.len(), 1);
    assert_eq!(service.waiting_for().await.unwrap().len(), 0);
    assert_eq!(
        agent_row(&service, running.id()).await.status(),
        &AgentStatus::Paused
    );
}

#[tokio::test]
async fn resume_after_update_prompts_sleeping_agents_and_lists_the_rest() {
    let fx = fixture();
    let (_git, service, asleep) = spawn_manual_worker(&fx).await;
    service
        .sleep(ProjectScope::Owner, asleep.id())
        .await
        .unwrap();
    let stopped =
        kas_app::testing::spawn_sample_worker(&service, asleep.project_id(), "stopped").await;
    service
        .stop(ProjectScope::Owner, stopped.id())
        .await
        .unwrap();
    let entry = |agent: &Agent| kas_app::ResumeEntry {
        agent_id: agent.id(),
        session_id: agent.session_id().cloned().unwrap(),
    };
    let missing = kas_app::ResumeEntry {
        agent_id: AgentId::from_uuid(fx.deps.ids.next_uuid()),
        session_id: SessionId::new("gone").unwrap(),
    };
    let outcome = service
        .resume_after_update(&[entry(&asleep), entry(&stopped), missing.clone()])
        .await;
    assert_eq!(outcome.resumed, vec![asleep.id()]);
    assert_eq!(outcome.not_resumed, vec![stopped.id(), missing.agent_id]);
    let prompts = fx.connector.session(asleep.id()).unwrap().record().prompts;
    assert_eq!(
        prompts.last().map(String::as_str),
        Some(UPDATE_RESUME_PROMPT)
    );
}

/// Cap 1, drain set, the live agent stopped while a second one waits: `(git, service, queued)`.
async fn queued_behind_a_stop_while_draining(
    fx: &Fixture,
) -> (tempfile::TempDir, AgentService, Agent) {
    fx.connector.assign_pids();
    let (git, project) = create_project(fx).await.unwrap();
    let service = agents(fx);
    service.set_live_cap(1);
    let live = spawn_kind(&service, project.id(), "live", AgentKind::Worker).await;
    let queued = spawn_kind(&service, project.id(), "queued", AgentKind::Worker).await;
    service.begin_drain().await.unwrap();
    service.stop(ProjectScope::Owner, live.id()).await.unwrap();
    (git, service, queued)
}

fn queued_ids(service: &AgentService) -> Vec<AgentId> {
    let (_, _, waiting) = service.slots_snapshot();
    waiting.into_iter().map(|entry| entry.agent).collect()
}

#[tokio::test]
async fn a_stop_while_draining_starts_no_queued_agent() {
    let fx = fixture();
    let (_git, service, queued) = queued_behind_a_stop_while_draining(&fx).await;
    assert_eq!(queued_ids(&service), vec![queued.id()]);
    assert!(fx.connector.session(queued.id()).is_none());
    assert_eq!(
        agent_row(&service, queued.id()).await.status(),
        &AgentStatus::Created
    );
}

#[tokio::test]
async fn ending_the_drain_starts_the_queued_agent() {
    let fx = fixture();
    let (_git, service, queued) = queued_behind_a_stop_while_draining(&fx).await;
    service.end_drain().await;
    assert_eq!(queued_ids(&service), Vec::<AgentId>::new());
    assert!(fx.connector.session(queued.id()).is_some());
    assert_ne!(
        agent_row(&service, queued.id()).await.status(),
        &AgentStatus::Created
    );
}
