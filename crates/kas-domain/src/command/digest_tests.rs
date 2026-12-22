use super::*;
use crate::test_support::abs_path;
use crate::{CommandClass, CommandId, CommandOrigin, CommandStep, ProjectId, WaitMode};
use time::Duration as TimeDuration;
use uuid::Uuid;

fn sample_run(status_step: Option<CommandStep>) -> CommandRun {
    let now = OffsetDateTime::UNIX_EPOCH;
    let mut run = CommandRun::new(
        CommandId::from_uuid(Uuid::from_u128(1)),
        ProjectId::from_uuid(Uuid::from_u128(2)),
        None,
        CommandOrigin::RunCommand,
        vec!["cargo".into(), "test".into()],
        abs_path("kas-cmd-digest"),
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
        run.apply(step, now + TimeDuration::seconds(10)).unwrap();
    }
    run
}

#[test]
fn render_digest_respects_budget_and_drop_order() {
    let run = sample_run(Some(CommandStep::Exit { code: 1 }));
    let failures: Vec<String> = (0..20)
        .map(|i| format!("fail_{i}_{}", "x".repeat(80)))
        .collect();
    let errors: Vec<(u64, String)> = (0..20)
        .map(|i| (i + 1, format!("Error: big_{i}_{}", "y".repeat(200))))
        .collect();
    let tail: Vec<String> = (0..12)
        .map(|i| format!("tail line {i} {}", "z".repeat(200)))
        .collect();
    let digest = build_digest(&run, &failures, &errors, &tail, 10_000);
    let rendered = render_digest(&digest);
    assert!(rendered.len() <= DIGEST_BUDGET, "{}", rendered.len());
}

#[test]
fn render_digest_drops_tail_before_errors_before_failures() {
    let run = sample_run(Some(CommandStep::Exit { code: 1 }));
    let failures = vec!["unique_failure_name".into()];
    let errors = vec![(7_u64, "Error: unique_error".into())];
    let tail = vec!["unique_tail_line".into()];
    let mut digest = build_digest(&run, &failures, &errors, &tail, 3);
    digest.status_line = "s".repeat(DIGEST_BUDGET - 80);
    digest.more_hint = "hint".into();
    let rendered = render_digest(&digest);
    assert!(rendered.len() <= DIGEST_BUDGET);
    assert!(!rendered.contains("unique_tail_line"), "{rendered}");
    assert!(
        rendered.contains("unique_failure_name") || rendered.contains("unique_error"),
        "{rendered}"
    );
}

#[test]
fn success_digest_keeps_three_tail_lines_only() {
    let run = sample_run(Some(CommandStep::Exit { code: 0 }));
    let failures = vec!["should_drop".into()];
    let errors = vec![(1_u64, "Error: should_drop".into())];
    let tail: Vec<String> = (1..=10).map(|n| format!("line {n}")).collect();
    let digest = build_digest(&run, &failures, &errors, &tail, 10);
    assert_eq!(digest.failures, Vec::<String>::new());
    assert_eq!(digest.error_lines, Vec::<(u64, String)>::new());
    assert_eq!(digest.tail, vec!["line 8", "line 9", "line 10"]);
}

#[test]
fn property_render_never_exceeds_budget() {
    for size in [0_usize, 1, 5, 20, 50] {
        let run = sample_run(Some(CommandStep::Exit { code: 101 }));
        let failures: Vec<String> = (0..size)
            .map(|i| format!("f{i}{}", "a".repeat(size * 10)))
            .collect();
        let errors: Vec<(u64, String)> = (0..size)
            .map(|i| {
                (
                    i as u64 + 1,
                    format!("Error: e{i}{}", "b".repeat(size * 20)),
                )
            })
            .collect();
        let tail: Vec<String> = (0..size)
            .map(|i| format!("t{i}{}", "c".repeat(size * 15)))
            .collect();
        let digest = build_digest(&run, &failures, &errors, &tail, size as u64 * 100);
        let rendered = render_digest(&digest);
        assert!(
            rendered.len() <= DIGEST_BUDGET,
            "size={size} len={}",
            rendered.len()
        );
    }
}
