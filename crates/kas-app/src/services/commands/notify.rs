//! Result and kill prompts delivered through [`crate::ports::MessageDeliverer`].

use super::CommandService;
use super::log_tap::{DigestTap, digest_body};
use super::state::State;
use kas_domain::{
    AgentId, CommandId, CommandRun, Killer, WaitMode, build_digest, killer_label, render_digest,
};
use std::collections::HashSet;

/// Builds the budgeted notify body for a finished run via [`render_digest`].
#[must_use]
pub fn result_prompt(
    run: &CommandRun,
    failures: &[String],
    errors: &[(u64, String)],
    tail: &[String],
    total_lines: u64,
) -> String {
    let digest = build_digest(run, failures, errors, tail, total_lines);
    render_digest(&digest)
}

/// Short kill notice for any wait mode.
#[must_use]
pub(super) fn kill_prompt(id: CommandId, by: &Killer, reason: &str) -> String {
    format!("command {id} was killed by {}: {reason}", killer_label(by))
}

/// Whether this finished run should get a result prompt.
#[must_use]
pub(super) fn should_result_notify(run: &CommandRun) -> bool {
    matches!(run.wait(), WaitMode::Notify) && run.agent().is_some() && run.status().is_finished()
}

pub(super) async fn deliver_result_notify(
    service: &CommandService,
    run: &CommandRun,
    tap: &DigestTap,
    failures: &[String],
) {
    if !should_result_notify(run) {
        return;
    }
    let Some(agent) = run.agent() else {
        return;
    };
    let id = run.id();
    let body = digest_body(run, failures, tap);
    deliver_once(service, NotifySet::Result, agent, id, body).await;
}

pub(super) async fn deliver_kill_notify(
    service: &CommandService,
    run: &CommandRun,
    by: &Killer,
    reason: &str,
) {
    let Some(agent) = run.agent() else {
        return;
    };
    let id = run.id();
    let body = kill_prompt(id, by, reason);
    deliver_once(service, NotifySet::Kill, agent, id, body).await;
}

#[derive(Clone, Copy)]
enum NotifySet {
    Result,
    Kill,
}

async fn deliver_once(
    service: &CommandService,
    which: NotifySet,
    agent: AgentId,
    id: CommandId,
    body: String,
) {
    {
        let mut state = service.lock_state();
        if !set_mut(&mut state, which).insert(id) {
            return;
        }
    }
    if service
        .deps
        .agents
        .get(agent)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return;
    }
    let delivered = body.len() as u64;
    let is_result = matches!(which, NotifySet::Result);
    if let Err(err) = service
        .deps
        .deliverer
        .deliver_inbox_prompt(agent, body)
        .await
    {
        tracing::warn!(%agent, %err, "command notify failed");
        let mut state = service.lock_state();
        set_mut(&mut state, which).remove(&id);
    } else if is_result {
        super::output_bytes::record_prompt(service, id, delivered).await;
    }
}

fn set_mut(state: &mut State, which: NotifySet) -> &mut HashSet<CommandId> {
    match which {
        NotifySet::Result => &mut state.result_notified,
        NotifySet::Kill => &mut state.kill_notified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::test_support::abs_path;
    use kas_domain::{
        CommandClass, CommandId, CommandOrigin, CommandProgress, CommandStep, DIGEST_BUDGET,
        ProjectId,
    };
    use time::{Duration as TimeDuration, OffsetDateTime};
    use uuid::Uuid;

    fn sample_run(status_step: Option<CommandStep>) -> CommandRun {
        let started = OffsetDateTime::UNIX_EPOCH;
        let mut run = CommandRun::new(
            CommandId::from_uuid(Uuid::from_u128(11)),
            ProjectId::from_uuid(Uuid::from_u128(22)),
            None,
            CommandOrigin::RunCommand,
            vec!["cargo".into(), "test".into(), "-p".into(), "foo".into()],
            abs_path("kas-cmd-notify"),
            CommandClass::Test,
            WaitMode::Notify,
            started,
        )
        .expect("run");
        run.apply(
            CommandStep::Start { pid: Some(7) },
            started + TimeDuration::seconds(2),
        )
        .expect("start");
        if let Some(step) = status_step {
            run.apply(step, started + TimeDuration::seconds(193))
                .expect("status");
        }
        run
    }

    #[test]
    fn result_prompt_exited_with_progress_and_tail() {
        let mut run = sample_run(Some(CommandStep::Exit { code: 101 }));
        run.set_progress(CommandProgress::Tests {
            passed: 10,
            failed: 1,
            skipped: 0,
            total: Some(20),
        });
        let lines: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
        let body = result_prompt(
            &run,
            &["foo::bar".into()],
            &[(5, "FAILED foo::bar".into())],
            &lines,
            10,
        );
        assert!(body.contains("exited 101"));
        assert!(body.contains("progress:"));
        assert!(body.contains("foo::bar"));
        assert!(body.contains("search_command_output"));
        assert!(body.len() <= DIGEST_BUDGET);
    }

    #[test]
    fn result_prompt_success_uses_three_tail_lines() {
        let run = sample_run(Some(CommandStep::Exit { code: 0 }));
        let lines: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
        let body = result_prompt(&run, &["x".into()], &[(1, "Error: x".into())], &lines, 10);
        assert!(body.contains("line 8"));
        assert!(body.contains("line 10"));
        assert!(!body.contains("failures:"));
        assert!(!body.contains("Error: x"));
    }

    #[test]
    fn kill_prompt_wording() {
        let id = CommandId::from_uuid(Uuid::from_u128(9));
        assert_eq!(
            kill_prompt(id, &Killer::User, "too heavy"),
            "command 00000000-0000-0000-0000-000000000009 was killed by the user: too heavy"
        );
    }
}
