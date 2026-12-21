//! Domain aggregate, size-bucket math and hint edges.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{
    HINT_FIRST_PASS_GAP, HINT_MIN_TASKS, HINT_TOKEN_RATIO, TaskSample, aggregate, size_bucket,
};
use crate::{Estimate, ProviderId, RoleName, TaskSize};
use std::time::Duration;

fn provider() -> ProviderId {
    ProviderId::new("claude").expect("provider")
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

fn sample(
    model: &str,
    role_name: &str,
    send_backs: u32,
    tokens: u64,
    size: Option<TaskSize>,
    active_secs: u64,
) -> TaskSample {
    TaskSample {
        provider: provider(),
        model: model.into(),
        role: role(role_name),
        send_backs,
        active: Duration::from_secs(active_secs),
        active_estimated: false,
        size,
        tokens,
    }
}

fn current_opus(role: &RoleName) -> Option<(ProviderId, String)> {
    if role.as_str().is_empty() {
        None
    } else {
        Some((provider(), "opus".into()))
    }
}

#[test]
fn groups_first_pass_rework_and_row_order() {
    let samples = vec![
        sample("opus", "ui", 0, 10, Some(TaskSize::S), 2),
        sample("opus", "core", 1, 20, Some(TaskSize::M), 4),
        sample("opus", "core", 0, 40, Some(TaskSize::M), 6),
        sample("sonnet", "core", 0, 5, None, 1),
    ];
    let stats = aggregate(&samples, &current_opus);
    assert_eq!(stats.rows.len(), 3);
    assert_eq!(stats.rows[0].role.as_str(), "core");
    assert_eq!(stats.rows[0].tasks, 2);
    assert_eq!(stats.rows[0].model, "opus");
    assert_eq!(stats.rows[1].model, "sonnet");
    assert_eq!(stats.rows[2].role.as_str(), "ui");
    let core = &stats.rows[0];
    assert!((core.first_pass_percent - 50.0).abs() < f64::EPSILON);
    assert!((core.rework_avg - 0.5).abs() < f64::EPSILON);
    assert_eq!(core.tokens_per_task, 30);
    assert_eq!(core.active_avg.m, Some(Duration::from_secs(5)));
    assert_eq!(core.active_avg.s, None);
    assert_eq!(stats.unattributed, 0);
}

#[test]
fn hours_map_to_size_buckets_and_missing_estimate_stays_out() {
    assert_eq!(
        size_bucket(Some(Estimate::Size(TaskSize::S))),
        Some(TaskSize::S)
    );
    assert_eq!(
        size_bucket(Estimate::from_hours(2.0).ok()),
        Some(TaskSize::S)
    );
    assert_eq!(
        size_bucket(Estimate::from_hours(2.1).ok()),
        Some(TaskSize::M)
    );
    assert_eq!(
        size_bucket(Estimate::from_hours(6.0).ok()),
        Some(TaskSize::M)
    );
    assert_eq!(
        size_bucket(Estimate::from_hours(6.1).ok()),
        Some(TaskSize::L)
    );
    assert_eq!(size_bucket(None), None);
    let samples = vec![
        sample(
            "opus",
            "core",
            0,
            10,
            size_bucket(Estimate::from_hours(2.0).ok()),
            8,
        ),
        sample("opus", "core", 0, 10, size_bucket(None), 99),
    ];
    let stats = aggregate(&samples, &current_opus);
    assert_eq!(stats.rows[0].tasks, 2);
    assert_eq!(stats.rows[0].active_avg.s, Some(Duration::from_secs(8)));
    assert_eq!(stats.rows[0].active_avg.m, None);
}

fn many(model: &str, n: u32, tokens: u64, send_backs: u32) -> Vec<TaskSample> {
    (0..n)
        .map(|_| sample(model, "core", send_backs, tokens, Some(TaskSize::S), 1))
        .collect()
}

#[test]
fn hint_needs_five_tasks_on_both_models() {
    assert_eq!(HINT_MIN_TASKS, 5);
    let mut four = many("opus", 5, 100, 0);
    four.extend(many("sonnet", 4, 70, 0));
    assert_eq!(aggregate(&four, &current_opus).hints.len(), 0);
    let mut five = many("opus", 5, 100, 0);
    five.extend(many("sonnet", 5, 70, 0));
    let hints = aggregate(&five, &current_opus).hints;
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].suggested.1, "sonnet");
}

#[test]
fn hint_token_ratio_edge_seventy_versus_seventy_one() {
    assert!((HINT_TOKEN_RATIO - 0.70).abs() < f64::EPSILON);
    let mut at = many("opus", 5, 100, 0);
    at.extend(many("sonnet", 5, 70, 0));
    assert_eq!(aggregate(&at, &current_opus).hints.len(), 1);
    let mut over = many("opus", 5, 100, 0);
    over.extend(many("sonnet", 5, 71, 0));
    assert_eq!(aggregate(&over, &current_opus).hints.len(), 0);
}

#[test]
fn hint_first_pass_gap_five_versus_six_points() {
    assert!((HINT_FIRST_PASS_GAP - 5.0).abs() < f64::EPSILON);
    // 5 tasks: 5 points = one failed first pass (80 vs 100 is 20; need 5 points).
    // 20 tasks: 19/20 = 95, 20/20 = 100 → 5 points; 18/20 = 90 → 10 points.
    let mut ok = many("opus", 20, 100, 0);
    let mut suggested: Vec<_> = (0..19)
        .map(|_| sample("sonnet", "core", 0, 70, Some(TaskSize::S), 1))
        .collect();
    suggested.push(sample("sonnet", "core", 1, 70, Some(TaskSize::S), 1));
    ok.extend(suggested);
    assert_eq!(aggregate(&ok, &current_opus).hints.len(), 1);

    let mut too_low = many("opus", 20, 100, 0);
    let mut worse: Vec<_> = (0..18)
        .map(|_| sample("sonnet", "core", 0, 70, Some(TaskSize::S), 1))
        .collect();
    worse.push(sample("sonnet", "core", 1, 70, Some(TaskSize::S), 1));
    worse.push(sample("sonnet", "core", 1, 70, Some(TaskSize::S), 1));
    too_low.extend(worse);
    assert_eq!(aggregate(&too_low, &current_opus).hints.len(), 0);
}

#[test]
fn one_hint_per_role_picks_lowest_tokens() {
    let mut samples = many("opus", 5, 100, 0);
    samples.extend(many("sonnet", 5, 70, 0));
    samples.extend(many("haiku", 5, 50, 0));
    let hints = aggregate(&samples, &current_opus).hints;
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].suggested.1, "haiku");
    assert_eq!(hints[0].tokens_per_task, (50, 100));
}

#[test]
fn window_starts_cover_seven_thirty_and_all() {
    use super::StatsWindow;
    use time::{OffsetDateTime, UtcOffset};
    let now = OffsetDateTime::UNIX_EPOCH + time::Duration::days(20_000);
    assert_eq!(
        StatsWindow::All.start(now, UtcOffset::UTC),
        OffsetDateTime::UNIX_EPOCH
    );
    let seven = StatsWindow::Last7Days.start(now, UtcOffset::UTC);
    let thirty = StatsWindow::Last30Days.start(now, UtcOffset::UTC);
    assert_eq!(now - seven, time::Duration::days(6));
    assert_eq!(now - thirty, time::Duration::days(29));
}
