use super::LimitKind;
use kas_providers::{ErrorPayload, LimitDialect, event_for_error, parse_headless_ndjson_at};
use time::macros::datetime;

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
