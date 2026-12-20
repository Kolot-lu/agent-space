use super::*;
use kas_domain::{Confidence, Estimate, PhaseId, TaskCommand, TaskSize};

async fn seeded_phase(fx: &Fixture) -> PhaseId {
    fx.service
        .upsert_phase(fx.project, None, phase_input(None, "Build"))
        .await
        .expect("phase")
        .id()
}

async fn phase_task(
    fx: &Fixture,
    phase: PhaseId,
    title: &str,
    estimate: Option<Estimate>,
    done: bool,
    active_hours: Option<u64>,
) {
    let task = make_task(fx, title).await;
    let mut stored = load_task(fx, task.id()).await;
    stored.set_phase(Some(phase));
    stored.set_estimate(estimate);
    if let Some(hours) = active_hours {
        stored.add_active_time(std::time::Duration::from_secs(hours.saturating_mul(3600)));
    }
    save_task(fx, &stored).await;
    fx.tasks
        .apply(kas_app::ProjectScope::Owner, task.id(), TaskCommand::Start)
        .await
        .expect("start");
    if done {
        fx.tasks
            .apply(
                kas_app::ProjectScope::Owner,
                task.id(),
                TaskCommand::SubmitForReview,
            )
            .await
            .expect("review");
        fx.tasks
            .apply(
                kas_app::ProjectScope::Owner,
                task.id(),
                TaskCommand::Approve,
            )
            .await
            .expect("done");
    }
}

fn hours_eq(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[tokio::test]
async fn phase_with_history_and_open_tasks_gets_forecast() {
    let fx = fixture("forecast-phase").await;
    let phase = seeded_phase(&fx).await;
    phase_task(
        &fx,
        phase,
        "done-core",
        Some(Estimate::Size(TaskSize::M)),
        true,
        Some(12),
    )
    .await;
    phase_task(
        &fx,
        phase,
        "open-core",
        Some(Estimate::Size(TaskSize::M)),
        false,
        None,
    )
    .await;
    let report = fx.service.progress(fx.project).await.expect("progress");
    let view = report
        .phases
        .iter()
        .find(|item| item.phase.id() == phase)
        .expect("phase view");
    let forecast = view.forecast.expect("forecast");
    assert!(forecast.p50_hours > 0.0);
    assert_eq!(forecast.samples, 1);
    assert_eq!(forecast.confidence, Confidence::Low);
    hours_eq(forecast.p50_hours, 12.0);

    let overview = fx
        .service
        .overview(fx.project, None)
        .await
        .expect("overview");
    assert!(overview.phases[0].forecast.is_some());
    let detail = fx.service.phase(fx.project, phase).await.expect("detail");
    assert_eq!(detail.view.forecast, view.forecast);
}

#[tokio::test]
async fn two_reads_on_the_same_day_match() {
    let fx = fixture("forecast-stable").await;
    let phase = seeded_phase(&fx).await;
    phase_task(&fx, phase, "open", Some(Estimate::Hours(4.0)), false, None).await;
    let first = fx.service.progress(fx.project).await.expect("first");
    fx.clock.advance(std::time::Duration::from_secs(60));
    let second = fx.service.progress(fx.project).await.expect("second");
    assert_eq!(first.phases[0].forecast, second.phases[0].forecast);
}

#[tokio::test]
async fn task_without_estimate_counts_as_six_hours() {
    let fx = fixture("forecast-default").await;
    let phase = seeded_phase(&fx).await;
    phase_task(&fx, phase, "open", None, false, None).await;
    let forecast = fx
        .service
        .progress(fx.project)
        .await
        .expect("progress")
        .phases[0]
        .forecast
        .expect("forecast");
    hours_eq(forecast.p50_hours, 6.0);
    hours_eq(forecast.p85_hours, 6.0);
    assert_eq!(forecast.confidence, Confidence::Low);
}
