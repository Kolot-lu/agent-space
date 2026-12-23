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
