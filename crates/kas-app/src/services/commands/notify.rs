//! Result and kill prompts delivered through [`crate::ports::MessageDeliverer`].

use kas_domain::{
    CommandId, CommandRun, Killer, WaitMode, build_digest, killer_label, render_digest,
};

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
