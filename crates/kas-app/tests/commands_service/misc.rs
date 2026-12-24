//! Cwd validation, list/load and finished-window eviction.

use super::support::{await_status, fixture, other_req, quick_script, run_heavy};
use kas_app::testing::FakeSystemMonitor;
use kas_app::{AppEvent, CommandFilter, ProjectScope};
use kas_domain::{CommandStatus, WaitMode};
use std::path::PathBuf;

#[tokio::test]
async fn cwd_validation_and_events_order() {
    let fx = fixture().await;
    fx.runner.push_script(quick_script(vec!["ok"], 0));
    let outside = fx
        .root
        .path()
        .parent()
        .unwrap()
        .join("kas-not-under-project");
    let cases: [(PathBuf, &str); 2] = [
        (PathBuf::from("relative"), "absolute"),
        (outside, "inside the project"),
    ];
    for (cwd, needle) in cases {
        let mut req = other_req(&fx, vec!["echo".into()]);
        req.cwd = Some(cwd.clone());
        let err = fx.service.run(req).await.unwrap_err();
        assert!(
            err.to_string().contains(needle),
            "cwd={cwd:?} expected {needle:?} in {err}"
        );
    }
    let before = fx.bus.published().len();
    let run = fx
        .service
        .run(other_req(&fx, vec!["echo".into(), "hi".into()]))
        .await
        .unwrap();
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    fx.service.tick().await;
    let events = fx.bus.published();
    assert!(events.len() > before);
    assert!(matches!(&events[before], AppEvent::CommandSaved { .. }));
}

#[tokio::test]
async fn list_filter_and_load() {
    let fx = fixture().await;
    fx.runner.push_script(quick_script(vec!["x"], 0));
    let run = run_heavy(&fx, None, WaitMode::Detached).await;
    await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
    let active = fx.service.list(CommandFilter::default());
    assert_eq!(active.len(), 0);
    let with_finished = fx.service.list(CommandFilter {
        include_finished: true,
        ..CommandFilter::default()
    });
    assert_eq!(with_finished.len(), 1);
    let (load, running, limits) = fx.service.load();
    assert_eq!(running, 0);
    assert_eq!(limits.heavy_cap, 2);
    assert_eq!(load.ram_used_percent, 40);
}

#[tokio::test]
async fn finished_window_evicts_old_runs() {
    let fx = fixture().await;
    let mut ids = Vec::new();
    for i in 0..25 {
        fx.runner
            .push_script(quick_script(vec![&format!("n{i}")], 0));
        let run = fx
            .service
            .run(other_req(&fx, vec!["echo".into(), format!("{i}")]))
            .await
            .unwrap();
        let id = run.id();
        await_status(&fx.service, id, CommandStatus::is_finished).await;
        ids.push(id);
    }
    let kept = fx.service.list(CommandFilter {
        include_finished: true,
        ..CommandFilter::default()
    });
    assert_eq!(kept.len(), 20);
    assert!(fx.service.get(ProjectScope::Owner, ids[0]).is_err());
    assert!(fx.service.get(ProjectScope::Owner, ids[4]).is_err());
    assert!(
        fx.service
            .get(ProjectScope::Owner, *ids.last().unwrap())
            .is_ok()
    );
    assert!(fx.service.output(ProjectScope::Owner, ids[0], 10).is_err());
}

#[tokio::test]
async fn idle_ticks_keep_publishing_fresh_load() {
    let fx = fixture().await;
    for ram in [40u8, 55, 70] {
        fx.monitor.set_load(FakeSystemMonitor::load_with_ram(ram));
        fx.service.tick().await;
    }
    let seen: Vec<u8> = fx
        .bus
        .published()
        .into_iter()
        .filter_map(|event| match event {
            AppEvent::SystemLoadSampled { load, .. } => Some(load.ram_used_percent),
            _ => None,
        })
        .collect();
    assert_eq!(seen, vec![40, 55, 70]);
}
