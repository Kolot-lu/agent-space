//! Table tests for [`kas_providers::classify_error`].

#![allow(clippy::expect_used, clippy::too_many_lines, clippy::unwrap_used)]

use kas_domain::LimitKind;
use kas_providers::{
    ErrorPayload, LimitDialect, classify_error, event_for_error, parse_headless_ndjson_at,
};
use time::OffsetDateTime;
use time::macros::datetime;

struct Case {
    name: &'static str,
    dialect: LimitDialect,
    message: &'static str,
    code: Option<i64>,
    http_status: Option<u16>,
    retry_after: Option<&'static str>,
    now: OffsetDateTime,
    expected_kind: Option<LimitKind>,
    expected_reset: Option<OffsetDateTime>,
}

fn run(case: &Case) {
    let raw = ErrorPayload {
        message: case.message,
        code: case.code,
        http_status: case.http_status,
        retry_after: case.retry_after,
    };
    let got = classify_error(case.dialect, &raw, case.now);
    let expected = case.expected_kind.map(|kind| (kind, case.expected_reset));
    assert_eq!(got, expected, "case {}", case.name);
}

#[test]
fn classifies_fixture_formats() {
    let now = datetime!(2026-03-18 14:00:00 +00:00);
    let cases = [
        Case {
            name: "claude_unix",
            dialect: LimitDialect::Claude,
            message: "Claude AI usage limit reached|1773849600",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Unknown),
            expected_reset: Some(OffsetDateTime::from_unix_timestamp(1_773_849_600).unwrap()),
        },
        Case {
            name: "claude_5h_before_3pm",
            dialect: LimitDialect::Claude,
            message: "5-hour limit reached · resets 3pm",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Window5h),
            expected_reset: Some(datetime!(2026-03-18 15:00:00 +00:00)),
        },
        Case {
            name: "claude_5h_after_3pm",
            dialect: LimitDialect::Claude,
            message: "5-hour limit reached · resets 3pm",
            code: None,
            http_status: None,
            retry_after: None,
            now: datetime!(2026-03-18 16:00:00 +00:00),
            expected_kind: Some(LimitKind::Window5h),
            expected_reset: Some(datetime!(2026-03-19 15:00:00 +00:00)),
        },
        Case {
            name: "claude_weekly_weekday",
            dialect: LimitDialect::Claude,
            message: "weekly limit reached · resets Mon 9am",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Weekly),
            expected_reset: Some(datetime!(2026-03-23 09:00:00 +00:00)),
        },
        Case {
            name: "claude_with_zone",
            dialect: LimitDialect::Claude,
            message: "weekly limit reached · resets Mon 9am (Europe/Paris)",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Weekly),
            expected_reset: Some(datetime!(2026-03-23 09:00:00 +00:00)),
        },
        Case {
            name: "cursor_usage",
            dialect: LimitDialect::Cursor,
            message: "You've hit your usage limit",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Unknown),
            expected_reset: None,
        },
        Case {
            name: "cursor_rate",
            dialect: LimitDialect::Cursor,
            message: "rate limit exceeded, try again later",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::RateLimit),
            expected_reset: None,
        },
        Case {
            name: "http_429_retry_seconds",
            dialect: LimitDialect::Generic,
            message: "rate limited",
            code: None,
            http_status: Some(429),
            retry_after: Some("120"),
            now,
            expected_kind: Some(LimitKind::RateLimit),
            expected_reset: Some(now + time::Duration::seconds(120)),
        },
        Case {
            name: "http_429_retry_date",
            dialect: LimitDialect::Generic,
            message: "Too Many Requests",
            code: None,
            http_status: Some(429),
            retry_after: Some("Wed, 18 Mar 2026 15:30:00 +0000"),
            now,
            expected_kind: Some(LimitKind::RateLimit),
            expected_reset: Some(datetime!(2026-03-18 15:30:00 +00:00)),
        },
        Case {
            name: "generic_too_many",
            dialect: LimitDialect::Generic,
            message: "Too Many Requests",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::RateLimit),
            expected_reset: None,
        },
        Case {
            name: "generic_overloaded",
            dialect: LimitDialect::Generic,
            message: "service overloaded, retry later",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::RateLimit),
            expected_reset: None,
        },
        Case {
            name: "garbage_time",
            dialect: LimitDialect::Claude,
            message: "5-hour limit reached · resets soon",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Window5h),
            expected_reset: None,
        },
        Case {
            name: "context_limit",
            dialect: LimitDialect::Generic,
            message: "context limit exceeded",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "auth_failed",
            dialect: LimitDialect::Generic,
            message: "authentication failed",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "invalid_model",
            dialect: LimitDialect::Claude,
            message: "invalid model",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "network_error",
            dialect: LimitDialect::Cursor,
            message: "network unreachable",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "tool_error",
            dialect: LimitDialect::Generic,
            message: "tool execution failed",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "output_token_limit",
            dialect: LimitDialect::Generic,
            message: "output token limit reached",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: None,
            expected_reset: None,
        },
        Case {
            name: "claude_hit_your_limit_zone",
            dialect: LimitDialect::Claude,
            message: "You've hit your limit · resets 3pm (Europe/Paris)",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Unknown),
            expected_reset: Some(datetime!(2026-03-18 15:00:00 +00:00)),
        },
        Case {
            name: "claude_session_limit_bullet",
            dialect: LimitDialect::Claude,
            message: "Session limit reached ∙ resets 7pm",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Window5h),
            expected_reset: Some(datetime!(2026-03-18 19:00:00 +00:00)),
        },
        Case {
            name: "claude_will_reset_at_zone_period",
            dialect: LimitDialect::Claude,
            message: "Claude usage limit reached. Your limit will reset at 3pm (Europe/Berlin).",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Unknown),
            expected_reset: Some(datetime!(2026-03-18 15:00:00 +00:00)),
        },
        Case {
            name: "claude_will_reset_at_half_hour",
            dialect: LimitDialect::Claude,
            message: "You've hit your limit. Your limit will reset at 3:30pm",
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind: Some(LimitKind::Unknown),
            expected_reset: Some(datetime!(2026-03-18 15:30:00 +00:00)),
        },
        Case {
            name: "claude_3pm_local_offset",
            dialect: LimitDialect::Claude,
            message: "5-hour limit reached · resets 3pm",
            code: None,
            http_status: None,
            retry_after: None,
            now: datetime!(2026-03-18 14:00:00 +01:00),
            expected_kind: Some(LimitKind::Window5h),
            expected_reset: Some(datetime!(2026-03-18 15:00:00 +01:00)),
        },
    ];
    for case in &cases {
        run(case);
    }
}

#[test]
fn headless_limit_emits_limit_hit_then_turn_finished() {
    let now = datetime!(2026-03-18 14:00:00 +00:00);
    let ndjson = r#"{"type":"result","subtype":"error","is_error":true,"result":"5-hour limit reached · resets 3pm"}"#;
    let events = parse_headless_ndjson_at(ndjson, LimitDialect::Claude, now);
    assert_eq!(events.len(), 2);
    match &events[0] {
        kas_domain::AgentEventKind::LimitHit {
            kind,
            resets_at,
            message,
        } => {
            assert_eq!(*kind, LimitKind::Window5h);
            assert_eq!(*resets_at, Some(datetime!(2026-03-18 15:00:00 +00:00)));
            assert!(message.contains("5-hour"));
        }
        other => panic!("expected LimitHit, got {other:?}"),
    }
    assert!(matches!(
        events[1],
        kas_domain::AgentEventKind::TurnFinished { .. }
    ));
}

#[test]
fn acp_error_payload_becomes_limit_hit() {
    let now = datetime!(2026-03-18 14:00:00 +00:00);
    let raw = ErrorPayload {
        message: "Claude AI usage limit reached|1773849600",
        code: Some(-32_000),
        http_status: None,
        retry_after: None,
    };
    let event = event_for_error(LimitDialect::Claude, &raw, now);
    assert!(matches!(
        event,
        kas_domain::AgentEventKind::LimitHit {
            kind: LimitKind::Unknown,
            ..
        }
    ));
}
