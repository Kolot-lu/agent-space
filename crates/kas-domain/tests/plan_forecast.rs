//! Contract tests for the Monte Carlo plan forecast.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::{
    Confidence, DurationSample, ProviderId, RemainingTask, RoleName, TaskId, forecast,
};
use uuid::Uuid;

fn tid(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

fn role(name: &str) -> RoleName {
    RoleName::new(name).expect("role")
}

fn provider(name: &str) -> ProviderId {
    ProviderId::new(name).expect("provider")
}

fn remaining(id: u128, hours: f64, deps: &[u128]) -> RemainingTask {
    RemainingTask {
        id: tid(id),
        role: role("core"),
        provider: None,
        estimate_hours: hours,
        depends_on: deps.iter().copied().map(tid).collect(),
    }
}

fn remaining_with(
    id: u128,
    hours: f64,
    role_name: &str,
    provider_id: Option<&str>,
    deps: &[u128],
) -> RemainingTask {
    RemainingTask {
        id: tid(id),
        role: role(role_name),
        provider: provider_id.map(provider),
        estimate_hours: hours,
        depends_on: deps.iter().copied().map(tid).collect(),
    }
}

fn sample(
    role_name: &str,
    provider_id: Option<&str>,
    estimate: f64,
    actual: f64,
) -> DurationSample {
    DurationSample {
        role: role(role_name),
        provider: provider_id.map(provider),
        estimate_hours: estimate,
        actual_hours: actual,
    }
}

fn hours_eq(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

fn four_six_hour_tasks() -> [RemainingTask; 4] {
    [
        remaining(1, 6.0, &[]),
        remaining(2, 6.0, &[]),
        remaining(3, 6.0, &[]),
        remaining(4, 6.0, &[]),
    ]
}

#[test]
fn no_history_four_six_hour_tasks_two_workers() {
    let tasks = four_six_hour_tasks();
    let result = forecast(&tasks, &[], 2, 2000, 7);
    hours_eq(result.p50_hours, 12.0);
    hours_eq(result.p85_hours, 12.0);
    assert_eq!(result.samples, 0);
    assert_eq!(result.confidence, Confidence::Low);
}

#[test]
fn chain_serialises_despite_three_workers() {
    let tasks = [
        remaining(1, 2.0, &[]),
        remaining(2, 2.0, &[1]),
        remaining(3, 2.0, &[2]),
    ];
    let result = forecast(&tasks, &[], 3, 2000, 11);
    hours_eq(result.p50_hours, 6.0);
    hours_eq(result.p85_hours, 6.0);
}

#[test]
fn history_ratio_two_doubles_makespan_and_is_seed_stable() {
    let tasks = four_six_hour_tasks();
    let history = vec![
        sample("core", None, 1.0, 2.0),
        sample("core", None, 2.0, 4.0),
        sample("core", None, 3.0, 6.0),
        sample("core", None, 4.0, 8.0),
        sample("core", None, 5.0, 10.0),
    ];
    let baseline = forecast(&tasks, &[], 2, 2000, 42);
    let scaled = forecast(&tasks, &history, 2, 2000, 42);
    hours_eq(scaled.p50_hours, 2.0 * baseline.p50_hours);
    let again = forecast(&tasks, &history, 2, 2000, 42);
    assert_eq!(scaled, again);
}

#[test]
fn fallback_uses_role_when_role_and_provider_are_short() {
    let tasks = [remaining_with(1, 6.0, "core", Some("claude"), &[])];
    let mut history = Vec::new();
    for _ in 0..4 {
        history.push(sample("core", Some("claude"), 1.0, 1.0));
    }
    for _ in 0..5 {
        history.push(sample("core", Some("cursor"), 1.0, 1.0));
    }
    for _ in 0..20 {
        history.push(sample("ui", Some("claude"), 1.0, 10.0));
    }
    let result = forecast(&tasks, &history, 1, 2000, 3);
    hours_eq(result.p50_hours, 6.0);
    hours_eq(result.p85_hours, 6.0);
    assert_eq!(result.samples, 29);
    assert_eq!(result.confidence, Confidence::Medium);
}

#[test]
fn clamping_caps_a_fifty_times_sample_at_ten() {
    let tasks = [remaining(1, 6.0, &[])];
    let history = [sample("core", None, 1.0, 50.0)];
    let result = forecast(&tasks, &history, 1, 2000, 5);
    hours_eq(result.p50_hours, 60.0);
    hours_eq(result.p85_hours, 60.0);
}

#[test]
fn dependency_cycle_terminates() {
    let tasks = [remaining(1, 2.0, &[2]), remaining(2, 3.0, &[1])];
    let result = forecast(&tasks, &[], 1, 200, 9);
    assert!(result.p50_hours.is_finite());
    assert!(result.p50_hours >= 5.0);
}

#[test]
fn zero_workers_matches_one_worker() {
    let tasks = [remaining(1, 6.0, &[]), remaining(2, 6.0, &[])];
    let none = forecast(&tasks, &[], 0, 500, 1);
    let one = forecast(&tasks, &[], 1, 500, 1);
    assert_eq!(none, one);
    hours_eq(none.p50_hours, 12.0);
}

#[test]
fn empty_remaining_is_zero() {
    let result = forecast(&[], &[], 2, 2000, 1);
    hours_eq(result.p50_hours, 0.0);
    hours_eq(result.p85_hours, 0.0);
    assert_eq!(result.confidence, Confidence::Low);
}
