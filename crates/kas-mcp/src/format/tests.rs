//! Unit tests for format helpers.

use super::agent::format_waiting_limit;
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
