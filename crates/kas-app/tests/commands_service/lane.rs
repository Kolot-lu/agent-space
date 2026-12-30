//! The light lane: a command known to be small may start beside a running heavy one.

use crate::support::{Fixture, await_status, eventually, fixture_heavy_cap_one, healthy_load};
use kas_app::ports::SystemLoad;
use kas_app::testing::FakeProcessScript;
use kas_app::{ProjectScope, RunCommandRequest};
use kas_domain::{CommandClass, CommandId, CommandRun, CommandStatus, Killer, WaitMode};
use std::time::Duration;

const GIB: u64 = 1 << 30;

/// Heavy cap one and a few checkouts inside the project.
async fn fixture() -> Fixture {
    let fx = fixture_heavy_cap_one().await;
    for name in ["one", "two", "three"] {
        let checkout = fx.root.path().join(name);
        std::fs::create_dir(&checkout).unwrap();
        std::fs::write(checkout.join(".git"), "gitdir: elsewhere").unwrap();
    }
    fx
}

fn request(fx: &Fixture, checkout: &str, script: &str) -> RunCommandRequest {
    RunCommandRequest {
        project: fx.project_id,
        agent: None,
        argv: vec!["sh".into(), "-c".into(), script.into()],
        // The project keeps its root as the folder scan resolved it (`/private/var/…` on
        // macOS, a verbatim path on Windows): a cwd must be written the same way.
        cwd: Some(
            std::fs::canonicalize(fx.root.path())
                .unwrap()
                .join(checkout),
        ),
        class: Some(CommandClass::Test),
        wait: WaitMode::Detached,
        env: Vec::new(),
        secrets: kas_app::ResolvedSecrets::empty(),
        task: None,
        description: None,
    }
}

/// Runs `script` to its end three times, each taking `seconds` with `peak` memory.
async fn train(fx: &Fixture, checkout: &str, script: &str, seconds: u64, peak: u64) {
    for _ in 0..3 {
        fx.runner.push_script(FakeProcessScript {
            delay: Some(Duration::from_secs(1)),
            rss_bytes: Some(peak),
            ..FakeProcessScript::default()
        });
        let kept = fx.history.len();
        let run = fx.service.run(request(fx, checkout, script)).await.unwrap();
        // The tick samples the memory of the running process.
        fx.service.tick().await;
        fx.clock.advance(Duration::from_secs(seconds));
        await_status(&fx.service, run.id(), CommandStatus::is_finished).await;
        eventually("the run in the history", async || {
            let now = fx.history.len();
            if now > kept { Ok(()) } else { Err(now) }
        })
        .await;
    }
}

/// Lets the lane see enough calm ticks.
async fn settle(fx: &Fixture) {
    for _ in 0..5 {
        fx.service.tick().await;
    }
}

/// Starts or queues a command whose process stays until killed.
async fn start(fx: &Fixture, checkout: &str, script: &str) -> CommandRun {
    fx.runner.push_script(FakeProcessScript::hanging(7));
    fx.service.run(request(fx, checkout, script)).await.unwrap()
}

fn get(fx: &Fixture, id: CommandId) -> CommandRun {
    fx.service.get(ProjectScope::Owner, id).unwrap()
}

fn is_running(run: &CommandRun) -> bool {
    matches!(run.status(), CommandStatus::Running { .. })
}

fn is_queued(run: &CommandRun) -> bool {
    matches!(run.status(), CommandStatus::Queued { .. })
}

async fn end(fx: &Fixture, id: CommandId) {
    fx.service
        .kill(ProjectScope::Owner, id, Killer::User, "enough".into())
        .await
        .unwrap();
    await_status(&fx.service, id, CommandStatus::is_finished).await;
}

async fn await_running(fx: &Fixture, id: CommandId) -> CommandRun {
    await_status(&fx.service, id, |status| {
        matches!(status, CommandStatus::Running { .. })
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn a_known_light_command_runs_beside_a_heavy_one() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    let heavy = start(&fx, "one", "build").await;
    settle(&fx).await;

    let light = start(&fx, "two", "check").await;

    assert!(is_running(&light), "{:?}", light.status());
    assert!(light.light_lane());
    assert!(!get(&fx, heavy.id()).light_lane());
    let (_, running_heavy, _) = fx.service.load();
    assert_eq!((running_heavy, fx.service.running_light()), (1, 1));
}

#[tokio::test(start_paused = true)]
async fn an_unknown_command_waits() {
    let fx = fixture().await;
    start(&fx, "one", "build").await;
    settle(&fx).await;

    let unknown = start(&fx, "two", "check").await;

    assert!(is_queued(&unknown), "{:?}", unknown.status());
}

#[tokio::test(start_paused = true)]
async fn a_slow_or_large_command_stays_heavy() {
    for (seconds, peak) in [(200, GIB), (90, 3 * GIB)] {
        let fx = fixture().await;
        train(&fx, "two", "check", seconds, peak).await;
        start(&fx, "one", "build").await;
        settle(&fx).await;

        let run = start(&fx, "two", "check").await;

        assert!(is_queued(&run), "{seconds} s, {peak} B: {:?}", run.status());
    }
}

#[tokio::test(start_paused = true)]
async fn little_memory_or_a_busy_cpu_keeps_the_lane_shut() {
    let short_of_memory = SystemLoad {
        // Enough for a heavy start, not for the lane on top of the running command.
        ram_available_bytes: 4 * GIB,
        ram_used_percent: 75,
        ..healthy_load()
    };
    let busy = SystemLoad {
        cpu_percent: 70,
        ..healthy_load()
    };
    for load in [short_of_memory, busy] {
        let fx = fixture().await;
        train(&fx, "two", "check", 90, GIB).await;
        start(&fx, "one", "build").await;
        fx.monitor.set_load(load.clone());
        settle(&fx).await;

        let run = start(&fx, "two", "check").await;

        assert!(is_queued(&run), "{load:?}: {:?}", run.status());
    }
}

#[tokio::test(start_paused = true)]
async fn the_same_checkout_waits() {
    let fx = fixture().await;
    train(&fx, "one", "check", 90, GIB).await;
    start(&fx, "one", "build").await;
    settle(&fx).await;

    let same = start(&fx, "one", "check").await;

    assert!(is_queued(&same), "{:?}", same.status());
}

#[tokio::test(start_paused = true)]
async fn one_light_command_at_a_time() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    train(&fx, "three", "lint", 30, GIB).await;
    start(&fx, "one", "build").await;
    settle(&fx).await;

    let first = start(&fx, "two", "check").await;
    let second = start(&fx, "three", "lint").await;

    assert!(is_running(&first));
    assert!(is_queued(&second), "{:?}", second.status());
    end(&fx, first.id()).await;
    assert!(await_running(&fx, second.id()).await.light_lane());
}

#[tokio::test(start_paused = true)]
async fn a_waiting_heavy_command_takes_the_slot_beside_the_light_one() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    let heavy = start(&fx, "one", "build").await;
    settle(&fx).await;
    let next = start(&fx, "three", "build").await;
    let light = start(&fx, "two", "check").await;
    assert!(is_queued(&next) && is_running(&light));

    end(&fx, heavy.id()).await;

    let next = await_running(&fx, next.id()).await;
    assert!(!next.light_lane());
    assert!(is_running(&get(&fx, light.id())));
}

#[tokio::test(start_paused = true)]
async fn a_heavy_command_held_by_the_lane_goes_before_more_light_ones() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    train(&fx, "three", "lint", 30, GIB).await;
    let heavy = start(&fx, "one", "build").await;
    settle(&fx).await;
    let light = start(&fx, "two", "check").await;
    // It builds in the checkout the light command is using.
    let next = start(&fx, "two", "build").await;

    end(&fx, heavy.id()).await;
    // Light, but behind the held command: it may not pass through the lane.
    let later = start(&fx, "three", "lint").await;
    settle(&fx).await;
    assert!(is_queued(&get(&fx, next.id())));
    assert!(is_queued(&get(&fx, later.id())));

    end(&fx, light.id()).await;
    assert!(!await_running(&fx, next.id()).await.light_lane());
}

#[tokio::test(start_paused = true)]
async fn a_light_run_that_turns_out_heavy_counts_as_heavy() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    train(&fx, "three", "lint", 30, GIB).await;
    let heavy = start(&fx, "one", "build").await;
    settle(&fx).await;
    let light = start(&fx, "two", "check").await;

    fx.clock.advance(Duration::from_secs(181));
    fx.service.tick().await;

    assert!(!get(&fx, light.id()).light_lane());
    assert!(is_running(&get(&fx, light.id())));
    let (_, running_heavy, _) = fx.service.load();
    assert_eq!(running_heavy, 2);
    let other = start(&fx, "three", "lint").await;
    assert!(is_queued(&other));
    end(&fx, heavy.id()).await;
    fx.service.tick().await;
    assert!(is_queued(&get(&fx, other.id())), "the slot is still taken");
}

#[tokio::test(start_paused = true)]
async fn the_setting_turns_the_lane_off() {
    let fx = fixture().await;
    train(&fx, "two", "check", 90, GIB).await;
    fx.governor.set_light_lane(false).await.unwrap();
    start(&fx, "one", "build").await;
    settle(&fx).await;

    let run = start(&fx, "two", "check").await;

    assert!(is_queued(&run), "{:?}", run.status());
}
