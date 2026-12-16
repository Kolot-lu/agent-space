//! Result and kill prompts delivered through [`crate::ports::MessageDeliverer`].

use kas_domain::{CommandId, CommandProgress, CommandRun, CommandStatus, Killer, WaitMode};
use time::OffsetDateTime;

/// Builds the ≤15-line notify body for a finished run (status, progress, last lines, hint).
#[must_use]
pub fn result_prompt(run: &CommandRun, last_lines: &[String]) -> String {
    let mut lines = Vec::with_capacity(15);
    lines.push(status_line(run));
    if let Some(summary) = progress_summary(run.progress()) {
        lines.push(summary);
    }
    let tail: Vec<&String> = last_lines.iter().rev().take(8).collect();
    let tail: Vec<&String> = tail.into_iter().rev().collect();
    if !tail.is_empty() {
        lines.push("--- last output ---".to_owned());
        for line in tail {
            if lines.len() >= 14 {
                break;
            }
            lines.push(line.to_owned());
        }
        if lines.len() < 15 {
            lines.push("---".to_owned());
        }
    }
    if lines.len() < 15 {
        lines.push(format!("More: command_output(\"{}\", tail=200)", run.id()));
    }
    lines.join("\n")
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

fn status_line(run: &CommandRun) -> String {
    let argv = shell_join(run.argv());
    let duration = format_duration(run.started_at(), run.finished_at(), run.queued_at());
    match run.status() {
        CommandStatus::Exited { code } => {
            format!("{argv} exited {code} after {duration}")
        }
        CommandStatus::Failed { message } => {
            format!("{argv} failed after {duration}: {message}")
        }
        CommandStatus::Killed { by, reason } => {
            format!(
                "{argv} killed by {} after {duration}: {reason}",
                killer_label(by)
            )
        }
        CommandStatus::Cancelled { by } => {
            format!("{argv} cancelled by {} after {duration}", killer_label(by))
        }
        CommandStatus::Queued { .. } | CommandStatus::Running { .. } => {
            format!("{argv} still active after {duration}")
        }
    }
}

fn progress_summary(progress: Option<&CommandProgress>) -> Option<String> {
    match progress? {
        CommandProgress::Tests {
            passed,
            failed,
            skipped,
            total,
        } => {
            let of = total.map_or_default(|t| format!(" of {t}"));
            Some(format!(
                "progress: {passed} passed, {failed} failed, {skipped} skipped{of}"
            ))
        }
        CommandProgress::Build { done, total } => {
            let of = total.map_or_default(|t| format!(" of {t}"));
            Some(format!("progress: {done} built{of}"))
        }
    }
}

fn killer_label(by: &Killer) -> &'static str {
    match by {
        Killer::User => "the user",
        Killer::Guard => "the guard",
        Killer::Coordinator(_) => "the coordinator",
        Killer::Agent(_) => "an agent",
    }
}

fn format_duration(
    started: Option<OffsetDateTime>,
    finished: Option<OffsetDateTime>,
    queued: OffsetDateTime,
) -> String {
    let start = started.unwrap_or(queued);
    let end = finished.unwrap_or(start);
    let secs = (end - start).whole_seconds().max(0);
    let minutes = secs / 60;
    let rem = secs % 60;
    if minutes > 0 {
        format!("{minutes}m {rem}s")
    } else {
        format!("{rem}s")
    }
}

fn shell_join(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| {
            if arg.is_empty() || arg.contains(char::is_whitespace) {
                format!("\"{arg}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use kas_domain::test_support::abs_path;
    use kas_domain::{
        CommandClass, CommandId, CommandOrigin, CommandProgress, CommandStep, ProjectId,
    };
    use time::Duration as TimeDuration;
    use uuid::Uuid;

    fn sample_run(status_step: Option<CommandStep>) -> CommandRun {
        let now = OffsetDateTime::UNIX_EPOCH;
        let mut run = CommandRun::new(
            CommandId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
            None,
            CommandOrigin::RunCommand,
            vec!["cargo".into(), "test".into(), "-p".into(), "foo".into()],
            abs_path("kas-cmd-notify"),
            CommandClass::Test,
            WaitMode::Notify,
            now,
        )
        .unwrap();
        run.apply(
            CommandStep::Start { pid: Some(1) },
            now + TimeDuration::seconds(1),
        )
        .unwrap();
        if let Some(step) = status_step {
            run.apply(step, now + TimeDuration::seconds(193)).unwrap();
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
        let body = result_prompt(&run, &lines);
        let expected = "\
cargo test -p foo exited 101 after 3m 12s
progress: 10 passed, 1 failed, 0 skipped of 20
--- last output ---
line 3
line 4
line 5
line 6
line 7
line 8
line 9
line 10
---
More: command_output(\"00000000-0000-0000-0000-000000000001\", tail=200)";
        assert_eq!(body, expected);
        assert!(body.lines().count() <= 15);
    }

    #[test]
    fn result_prompt_failed_without_tail() {
        let run = sample_run(Some(CommandStep::Fail {
            message: "could not start".into(),
        }));
        let body = result_prompt(&run, &[]);
        assert_eq!(
            body,
            "cargo test -p foo failed after 3m 12s: could not start\n\
More: command_output(\"00000000-0000-0000-0000-000000000001\", tail=200)"
        );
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
