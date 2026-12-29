//! A permission request stops being pending when nobody waits for its answer any more.

use super::*;
use kas_app::AppError;
use kas_domain::AgentEventKind;

struct Asking {
    fx: Fixture,
    _git: tempfile::TempDir,
    service: AgentService,
    agent: Agent,
    request: PermissionRequestId,
}

/// A worker in the middle of a turn, waiting for the answer to a permission request.
async fn asking() -> Asking {
    let fx = fixture();
    let (git, service, agent) =
        spawn_worker_prompted(&fx, PermissionMode::Manual, "need tool").await;
    let request = ask(&fx, agent.id()).await;
    Asking {
        fx,
        _git: git,
        service,
        agent,
        request,
    }
}

async fn ask(fx: &Fixture, agent: AgentId) -> PermissionRequestId {
    fx.connector
        .session(agent)
        .unwrap()
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run ls".into(),
            options: allow_options(),
            mcp_server: None,
            paths: Vec::new(),
        })
        .await
        .unwrap()
}

impl Asking {
    async fn assert_closed(&self) {
        let request = self.fx.deps.permissions.get(self.request).await.unwrap();
        assert_eq!(request.unwrap().status(), &PermissionStatus::Cancelled);
        let pending = self
            .service
            .list_pending_permissions(self.agent.project_id())
            .await
            .unwrap();
        assert_eq!(pending, Vec::new());
        assert!(self.fx.bus.published().iter().any(|event| matches!(
            event,
            AppEvent::PermissionSaved { request }
                if request.id() == self.request
                    && *request.status() == PermissionStatus::Cancelled
        )));
    }

    async fn status(&self) -> AgentStatus {
        let agent = self.service.get(ProjectScope::Owner, self.agent.id()).await;
        agent.unwrap().status().clone()
    }

    async fn answer(&self) -> AppResult<PermissionRequest> {
        self.service
            .answer_permission(
                ProjectScope::Owner,
                self.request,
                "allow".into(),
                Answerer::User,
            )
            .await
    }
}

#[tokio::test]
async fn pause_closes_the_request_and_a_late_answer_is_refused() {
    let t = asking().await;
    t.service
        .pause(ProjectScope::Owner, t.agent.id())
        .await
        .unwrap();
    t.assert_closed().await;
    let err = t.answer().await.expect_err("too late");
    assert!(
        matches!(
            err,
            AppError::Domain(kas_domain::DomainError::PermissionAlreadyResolved)
        ),
        "{err:?}"
    );
    assert_eq!(
        t.fx.connector
            .session(t.agent.id())
            .unwrap()
            .record()
            .answers,
        Vec::new()
    );
}

#[tokio::test]
async fn an_answer_racing_pause_ends_with_one_of_the_two() {
    let t = asking().await;
    let (answered, paused) = tokio::join!(
        t.answer(),
        t.service.pause(ProjectScope::Owner, t.agent.id())
    );
    let request = t.fx.deps.permissions.get(t.request).await.unwrap().unwrap();
    match (answered, paused) {
        // The answer went first and reached the session, then the turn was stopped.
        (Ok(_), Ok(_)) => assert!(matches!(
            request.status(),
            PermissionStatus::Answered { .. }
        )),
        (Err(err), Ok(_)) => {
            assert!(
                matches!(
                    err,
                    AppError::Domain(kas_domain::DomainError::PermissionAlreadyResolved)
                ),
                "{err:?}"
            );
            assert_eq!(request.status(), &PermissionStatus::Cancelled);
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[tokio::test]
async fn stop_closes_the_request() {
    let t = asking().await;
    t.service
        .stop(ProjectScope::Owner, t.agent.id())
        .await
        .unwrap();
    t.assert_closed().await;
}

#[tokio::test]
async fn a_session_that_exits_closes_the_request() {
    let t = asking().await;
    t.fx.connector
        .session(t.agent.id())
        .unwrap()
        .emit(AgentEventKind::Exited { exit_code: Some(1) })
        .await;
    t.assert_closed().await;
}

#[tokio::test]
async fn stopping_the_daemon_closes_the_request() {
    let t = asking().await;
    t.service.suspend_all().await;
    t.assert_closed().await;
}

#[tokio::test]
async fn recovery_after_a_crash_closes_the_request() {
    let t = asking().await;
    agents(&t.fx).recover_after_crash().await.unwrap();
    t.assert_closed().await;
}

#[tokio::test]
async fn a_request_from_a_turn_that_was_stopped_is_not_left_pending() {
    let t = asking().await;
    t.service
        .pause(ProjectScope::Owner, t.agent.id())
        .await
        .unwrap();
    let session = t.fx.connector.session(t.agent.id()).unwrap();
    let late = session
        .request_permission(PermissionPrompt {
            tool_title: "Bash".into(),
            description: "run rm".into(),
            options: allow_options(),
            mcp_server: None,
            paths: Vec::new(),
        })
        .await;
    assert!(late.is_err(), "the provider is told it was not taken");
    let pending = t
        .service
        .list_pending_permissions(t.agent.project_id())
        .await
        .unwrap();
    assert_eq!(pending, Vec::new());
}

#[tokio::test]
async fn the_end_of_a_turn_ends_the_wait_and_closes_the_request() {
    let t = asking().await;
    t.fx.connector
        .session(t.agent.id())
        .unwrap()
        .emit_turn_finished()
        .await;
    t.assert_closed().await;
    assert_eq!(t.status().await, AgentStatus::Idle);
}

#[tokio::test]
async fn an_answer_the_session_no_longer_knows_does_not_leave_the_agent_waiting() {
    let t = asking().await;
    t.fx.connector
        .session(t.agent.id())
        .unwrap()
        .forget_next_request();
    let err = t.answer().await.expect_err("the session refused");
    assert!(matches!(err, AppError::NotFound { .. }), "{err:?}");
    assert_eq!(t.status().await, AgentStatus::Running);
}
