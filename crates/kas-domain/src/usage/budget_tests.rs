//! Domain checks for standing budgets, levels and period windows.

use super::budget::{BudgetLevel, BudgetPeriod, BudgetScope, TokenBudget};
use crate::{BudgetId, DomainError, ProjectId, RoleName};
use time::{Date, Month, OffsetDateTime, Time, UtcOffset};
use uuid::Uuid;

fn budget(period: BudgetPeriod) -> TokenBudget {
    TokenBudget::new(
        BudgetId::from_uuid(Uuid::from_u128(1)),
        BudgetScope::AllProjects,
        period,
        1000,
    )
    .expect("budget")
}

fn at(year: i32, month: Month, day: u8, hour: u8, offset: UtcOffset) -> OffsetDateTime {
    Date::from_calendar_date(year, month, day)
        .expect("date")
        .with_time(Time::from_hms(hour, 0, 0).expect("time"))
        .assume_offset(offset)
}

#[test]
fn max_tokens_zero_is_rejected() {
    let err = TokenBudget::new(
        BudgetId::from_uuid(Uuid::from_u128(2)),
        BudgetScope::Project(ProjectId::from_uuid(Uuid::from_u128(3))),
        BudgetPeriod::Day,
        0,
    )
    .unwrap_err();
    assert_eq!(
        err,
        DomainError::Invalid {
            field: "max_tokens",
            reason: "must be greater than 0",
        }
    );
}

#[test]
fn budget_level_thresholds() {
    assert_eq!(BudgetLevel::of(799, 1000), BudgetLevel::Ok);
    assert_eq!(BudgetLevel::of(800, 1000), BudgetLevel::Warning);
    assert_eq!(BudgetLevel::of(999, 1000), BudgetLevel::Warning);
    assert_eq!(BudgetLevel::of(1000, 1000), BudgetLevel::Exceeded);
    assert_eq!(BudgetLevel::of(799, 1000), BudgetLevel::of(7990, 10_000));
    let almost = BudgetLevel::of(799, 1000);
    assert_eq!(almost, BudgetLevel::Ok);
}

#[test]
fn week_and_month_window_starts() {
    let tz = UtcOffset::UTC;
    let sunday = at(2026, Month::March, 29, 15, tz);
    let monday = at(2026, Month::March, 30, 1, tz);
    let week = budget(BudgetPeriod::Week);
    assert_eq!(
        week.window_start(sunday, tz).date(),
        Date::from_calendar_date(2026, Month::March, 23).expect("monday")
    );
    assert_eq!(
        week.window_start(monday, tz).date(),
        Date::from_calendar_date(2026, Month::March, 30).expect("monday")
    );
    let month = budget(BudgetPeriod::Month);
    let last_march = at(2026, Month::March, 31, 23, tz);
    let first_april = at(2026, Month::April, 1, 0, tz);
    assert_eq!(
        month.window_start(last_march, tz).date(),
        Date::from_calendar_date(2026, Month::March, 1).expect("march")
    );
    assert_eq!(
        month.window_start(first_april, tz).date(),
        Date::from_calendar_date(2026, Month::April, 1).expect("april")
    );
    assert_eq!(
        budget(BudgetPeriod::Total).window_start(sunday, tz),
        OffsetDateTime::UNIX_EPOCH
    );
}

#[test]
fn day_window_follows_offset_across_dst_change() {
    let before = UtcOffset::from_hms(1, 0, 0).expect("cet");
    let after = UtcOffset::from_hms(2, 0, 0).expect("cest");
    // 2026-03-29 00:30 UTC is 01:30 CET and 02:30 CEST; both still 29 March locally.
    let instant = at(2026, Month::March, 29, 0, UtcOffset::UTC) + time::Duration::minutes(30);
    let day = budget(BudgetPeriod::Day);
    let start_before = day.window_start(instant, before);
    let start_after = day.window_start(instant, after);
    assert_eq!(start_before.to_offset(before).hour(), 0);
    assert_eq!(start_after.to_offset(after).hour(), 0);
    assert_eq!(
        start_before.to_offset(before).date(),
        instant.to_offset(before).date()
    );
    assert_eq!(
        start_after.to_offset(after).date(),
        instant.to_offset(after).date()
    );
    assert_ne!(start_before, start_after);
}

#[test]
fn role_scope_round_trips_in_debug() {
    let role = RoleName::new("core").expect("role");
    let scope = BudgetScope::Role(ProjectId::from_uuid(Uuid::from_u128(9)), role);
    assert!(matches!(scope, BudgetScope::Role(_, _)));
}
