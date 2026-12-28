//! Unit tests for format helpers.

use super::agent::{SessionNote, format_agent_with_limits, format_waiting_limit};
use super::events::format_agent_event_kind;
use kas_domain::{AgentEventKind, LimitKind};
use time::UtcOffset;

#[test]
fn formats_limit_hit_with_reset_time() {
    let resets_at = time::Date::from_calendar_date(2026, time::Month::March, 18)
        .expect("date")
        .with_hms(15, 0, 0)
        .expect("time")
        .assume_offset(time::UtcOffset::from_hms(1, 0, 0).expect("offset"));
    let kind = AgentEventKind::LimitHit {
        kind: LimitKind::Window5h,
        resets_at: Some(resets_at),
        message: "5-hour limit reached".into(),
    };
    assert_eq!(
        format_agent_event_kind(&kind),
        "limit hit window_5h · resets 2026-03-18T15:00:00+01:00"
    );
}

#[test]
fn formats_limit_hit_unknown_reset() {
    let kind = AgentEventKind::LimitHit {
        kind: LimitKind::Unknown,
        resets_at: None,
        message: "usage limit".into(),
    };
    assert_eq!(
        format_agent_event_kind(&kind),
        "limit hit unknown · reset unknown"
    );
}

#[test]
fn waiting_limit_status_resumes_when_reset_known() {
    let resets_at = time::OffsetDateTime::UNIX_EPOCH + time::Duration::hours(15);
    assert_eq!(
        format_waiting_limit(Some(resets_at), None, UtcOffset::UTC),
        "waiting for limit · resumes 15:00"
    );
}

#[test]
fn waiting_limit_status_checking_again_when_reset_unknown() {
    let next_check =
        time::OffsetDateTime::UNIX_EPOCH + time::Duration::hours(14) + time::Duration::minutes(20);
    assert_eq!(
        format_waiting_limit(None, Some(next_check), UtcOffset::UTC),
        "waiting for limit · checking again 14:20"
    );
}

fn sample_agent() -> kas_domain::Agent {
    use std::str::FromStr;
    kas_app::testing::sample_worker(
        kas_domain::AgentId::from_str("00000000-0000-0000-0000-000000000001").expect("agent id"),
        kas_domain::ProjectId::from_str("00000000-0000-0000-0000-000000000002").expect("project"),
        "w",
    )
}

#[test]
fn queued_agent_shows_its_slot_position() {
    let line =
        format_agent_with_limits(&sample_agent(), &[], UtcOffset::UTC, SessionNote::Queued(2));
    assert!(
        line.contains("status=queued for a session slot (#2) "),
        "{line}"
    );
}

#[test]
fn limit_wait_without_a_session_says_asleep() {
    use kas_domain::AgentCommand;
    let mut agent = sample_agent();
    for command in [
        AgentCommand::Start,
        AgentCommand::SessionReady,
        AgentCommand::TurnStarted,
        AgentCommand::LimitHit {
            provider: agent.model().provider.clone(),
            resets_at: None,
        },
    ] {
        agent.apply(command).expect("transition");
    }
    let asleep = format_agent_with_limits(&agent, &[], UtcOffset::UTC, SessionNote::LimitAsleep);
    assert!(
        asleep.contains("status=waiting for limit · asleep "),
        "{asleep}"
    );
    let live = format_agent_with_limits(&agent, &[], UtcOffset::UTC, SessionNote::None);
    assert!(live.contains("status=waiting_limit "), "{live}");
}

fn task_with_id(id: &str, title: &str) -> kas_domain::Task {
    use std::str::FromStr;
    kas_domain::Task::new(
        kas_domain::TaskId::from_str(id).expect("task id"),
        kas_domain::ProjectId::from_str("00000000-0000-0000-0000-000000000002").expect("project"),
        kas_domain::TaskTitle::new(title).expect("title"),
        kas_domain::TaskSpec::default(),
        kas_domain::RoleName::new("worker").expect("role"),
    )
}

#[test]
fn a_short_task_id_is_the_shortest_start_no_other_task_shares() {
    use super::task_list::short_task_ids;
    use crate::handler::task_ref::match_task;

    let tasks = [
        task_with_id("01a2b8a3-2c71-71fe-952d-a73c435b65b7", "Twin"),
        task_with_id("01a2b8a3-2c72-7000-8000-000000000001", "Other twin"),
        task_with_id("01a2ffff-0000-7000-8000-000000000002", "Alone"),
    ];
    let short = short_task_ids(&tasks, 8);
    let shown: Vec<&str> = tasks
        .iter()
        .map(|task| short[&task.id()].as_str())
        .collect();
    assert_eq!(shown, ["01a2b8a3-2c71", "01a2b8a3-2c72", "01a2ffff"]);
    for (task, id) in tasks.iter().zip(&shown) {
        assert_eq!(match_task(id, &tasks), Ok(task.id()));
    }
    assert_eq!(match_task("01A2FFFF", &tasks), Ok(tasks[2].id()));

    let several = match_task("01a2b8a3", &tasks).expect_err("two tasks");
    assert!(several.contains("is not unique"), "{several}");
    assert!(several.contains("\"Twin\""), "{several}");
    assert!(several.contains("\"Other twin\""), "{several}");
    let short_one = match_task("01a2", &tasks).expect_err("too short");
    assert!(short_one.starts_with("invalid task id"), "{short_one}");
}
