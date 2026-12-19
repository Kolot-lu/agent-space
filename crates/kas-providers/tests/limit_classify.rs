//! Table tests for [`kas_providers::classify_error`].

#![allow(clippy::expect_used, clippy::too_many_lines, clippy::unwrap_used)]

#[path = "limit_classify/classify_fixtures.rs"]
mod classify_fixtures;
#[path = "limit_classify/headless_acp.rs"]
mod headless_acp;

use kas_domain::LimitKind;
use kas_providers::{ErrorPayload, LimitDialect, classify_error};
use time::OffsetDateTime;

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

impl Case {
    fn text(
        name: &'static str,
        dialect: LimitDialect,
        message: &'static str,
        now: OffsetDateTime,
        expected_kind: Option<LimitKind>,
        expected_reset: Option<OffsetDateTime>,
    ) -> Self {
        Self {
            name,
            dialect,
            message,
            code: None,
            http_status: None,
            retry_after: None,
            now,
            expected_kind,
            expected_reset,
        }
    }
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
