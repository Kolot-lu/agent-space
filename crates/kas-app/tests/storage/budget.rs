//! Build output is kept within the device budget without touching worktrees in use.

use super::fx::{Fx, fx};
use kas_app::ports::ScannedNode;
use kas_app::testing::{FakeProcessScript, FakeSettingsRepo, scanned};
use kas_app::{CommandService, RunCommandRequest, SettingsRepo};
use kas_domain::{
    Agent, AgentCommand, AgentKind, AgentWorkspace, CommandClass, PermissionMode, StorageItemKind,
    WaitMode,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};

const GIB: u64 = 1 << 30;
const NOTHING: [PathBuf; 0] = [];

fn worktree(fx: &Fx, name: &str) -> PathBuf {
    fx.project.root().join(".kas/worktrees").join(name)
}

fn target(fx: &Fx, name: &str) -> PathBuf {
    worktree(fx, name).join("target")
}

/// A worktree with 30 GiB of build output, last used `used` hours after the epoch.
fn node(fx: &Fx, name: &str, used: i64) -> ScannedNode {
    let rel = format!("worktrees/{name}");
    let mut cache = scanned(
        StorageItemKind::Cache,
        &format!("{rel}/target"),
        target(fx, name),
        30 * GIB,
    );
    cache.modified_at = OffsetDateTime::UNIX_EPOCH + Duration::hours(used);
    let mut node = scanned(
        StorageItemKind::Worktree,
        &rel,
        worktree(fx, name),
        31 * GIB,
    );
    node.children = vec![cache];
    node
}

async fn budget(fx: &Fx, bytes: u64) {
    let settings = Arc::new(FakeSettingsRepo::new());
    settings.save_build_budget(Some(bytes)).await.unwrap();
    fx.storage.bind_build_budget_store(settings);
    fx.scanner.set_volume_space(500 * GIB, 1000 * GIB);
}

async fn planted(fx: &Fx, names: &[(&str, i64)]) {
    for (name, _) in names {
        std::fs::create_dir_all(worktree(fx, name)).unwrap();
    }
    fx.plant(
        names
            .iter()
            .map(|(name, used)| node(fx, name, *used))
            .collect(),
    );
    fx.scan().await;
}

/// An idle agent working in the worktree `name`.
async fn agent_in(fx: &Fx, name: &str) -> Agent {
    let mut agent = fx
        .spawn_agent(name, "qa", AgentKind::Worker, PermissionMode::Auto)
        .await
        .unwrap();
    agent.set_workspace(AgentWorkspace::Worktree {
        cwd: worktree(fx, name),
        repo: fx.project.repos()[0].id(),
        others: Vec::new(),
        read_only: Vec::new(),
    });
    fx.deps.agents.save(&agent).await.unwrap();
    agent
}

async fn apply(fx: &Fx, agent: &mut Agent, command: AgentCommand) {
    agent.apply(command).unwrap();
    fx.deps.agents.save(agent).await.unwrap();
}

async fn run_in(fx: &Fx, commands: &Arc<CommandService>, name: &str) {
    std::fs::create_dir_all(worktree(fx, name)).unwrap();
    commands
        .run(RunCommandRequest {
            project: fx.project.id(),
            agent: None,
            argv: vec!["cargo".into(), "test".into()],
            cwd: Some(worktree(fx, name)),
            class: Some(CommandClass::Test),
            wait: WaitMode::Detached,
            secrets: kas_app::ResolvedSecrets::empty(),
            env: Vec::new(),
            task: None,
            description: None,
        })
        .await
        .unwrap();
}

async fn wait_for_check(fx: &Fx) {
    for _ in 0..200 {
        if fx.scanner.build_checks() > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(fx.scanner.build_checks() > 0, "no build output was checked");
}

#[tokio::test]
async fn over_budget_frees_unused_then_stopped_then_oldest_idle_down_to_eighty_percent() {
    let fx = fx().await;
    let mut stopped = agent_in(&fx, "stopped").await;
    apply(&fx, &mut stopped, AgentCommand::Stop).await;
    agent_in(&fx, "older").await;
    agent_in(&fx, "newer").await;
    budget(&fx, 100 * GIB).await;
    planted(
        &fx,
        &[("stopped", 3), ("older", 1), ("newer", 4), ("unused", 2)],
    )
    .await;

    let freed = fx.storage.enforce_build_budget().await;

    assert_eq!(freed, 60 * GIB);
    assert_eq!(
        fx.scanner.moved(),
        vec![target(&fx, "unused"), target(&fx, "stopped")]
    );
    let output = fx.storage.build_output(fx.project.id()).await;
    assert_eq!(output.bytes, 60 * GIB);
    assert_eq!(output.budget_bytes, 100 * GIB);
    assert!(!output.budget_is_default);
    assert_eq!(output.last_freed.unwrap().freed_bytes, 60 * GIB);
    assert_eq!(fx.storage.enforce_build_budget().await, 0);
}

#[tokio::test]
async fn under_budget_frees_nothing() {
    let fx = fx().await;
    budget(&fx, 100 * GIB).await;
    planted(&fx, &[("one", 1)]).await;

    assert_eq!(fx.storage.enforce_build_budget().await, 0);
    assert_eq!(fx.scanner.moved(), NOTHING);
}

#[tokio::test]
async fn an_agent_in_a_turn_and_a_command_protect_their_worktree() {
    let fx = fx().await;
    let mut busy = agent_in(&fx, "busy").await;
    apply(&fx, &mut busy, AgentCommand::TurnStarted).await;
    planted(&fx, &[("busy", 1), ("building", 2), ("free", 3)]).await;
    let (commands, _) = fx.commands_with(FakeProcessScript::hanging(1));
    run_in(&fx, &commands, "building").await;
    budget(&fx, 1).await;

    fx.storage.enforce_build_budget().await;

    assert_eq!(fx.scanner.moved(), vec![target(&fx, "free")]);
}

#[tokio::test]
async fn a_command_that_starts_after_the_choice_keeps_the_output() {
    let fx = fx().await;
    budget(&fx, 1).await;
    planted(&fx, &[("late", 1)]).await;
    let (commands, _) = fx.commands_with(FakeProcessScript::hanging(1));
    fx.scanner.hold_build_checks();
    let storage = Arc::clone(&fx.storage);
    let pass = tokio::spawn(async move { storage.enforce_build_budget().await });
    wait_for_check(&fx).await;

    run_in(&fx, &commands, "late").await;
    fx.scanner.release_build_checks();

    assert_eq!(pass.await.unwrap(), 0);
    assert_eq!(fx.scanner.moved(), NOTHING);
}

#[tokio::test]
async fn a_turn_that_starts_after_the_choice_keeps_the_output() {
    let fx = fx().await;
    let mut agent = agent_in(&fx, "late").await;
    budget(&fx, 1).await;
    planted(&fx, &[("late", 1)]).await;
    fx.scanner.hold_build_checks();
    let storage = Arc::clone(&fx.storage);
    let pass = tokio::spawn(async move { storage.enforce_build_budget().await });
    wait_for_check(&fx).await;

    apply(&fx, &mut agent, AgentCommand::TurnStarted).await;
    fx.scanner.release_build_checks();

    assert_eq!(pass.await.unwrap(), 0);
    assert_eq!(fx.scanner.moved(), NOTHING);
}

#[tokio::test]
async fn only_ignored_output_of_agent_worktrees_is_freed() {
    let fx = fx().await;
    budget(&fx, 1).await;
    std::fs::create_dir_all(worktree(&fx, "tracked")).unwrap();
    // A `target` outside any worktree, such as one in the user's own checkout.
    let mut other = scanned(
        StorageItemKind::Other,
        "checkout",
        fx.project.root().to_path_buf(),
        40 * GIB,
    );
    other.children = vec![scanned(
        StorageItemKind::Cache,
        "checkout/target",
        fx.project.root().join("target"),
        40 * GIB,
    )];
    fx.plant(vec![other, node(&fx, "tracked", 1)]);
    fx.scan().await;
    fx.scanner.refuse_build_output(target(&fx, "tracked"));

    assert_eq!(fx.storage.enforce_build_budget().await, 0);
    assert_eq!(fx.scanner.moved(), NOTHING);
}

#[tokio::test]
async fn a_low_disk_frees_output_within_the_budget() {
    let fx = fx().await;
    budget(&fx, 500 * GIB).await;
    planted(&fx, &[("a", 1), ("b", 2), ("c", 3)]).await;
    // The line is 30 GiB; freeing stops at 37.5 GiB.
    fx.scanner.set_volume_space(5 * GIB, 1000 * GIB);

    fx.storage.enforce_build_budget().await;

    assert_eq!(fx.scanner.moved(), vec![target(&fx, "a"), target(&fx, "b")]);
}

#[tokio::test]
async fn a_low_disk_takes_compiler_output_of_every_worktree_before_any_dependencies() {
    let fx = fx().await;
    budget(&fx, 500 * GIB).await;
    let nodes = [("a", 1), ("b", 2)].map(|(name, used)| {
        std::fs::create_dir_all(worktree(&fx, name)).unwrap();
        let mut planted = node(&fx, name, used);
        planted.children.push(scanned(
            StorageItemKind::Cache,
            &format!("worktrees/{name}/node_modules"),
            worktree(&fx, name).join("node_modules"),
            30 * GIB,
        ));
        planted
    });
    fx.plant(nodes.into());
    fx.scan().await;
    fx.scanner.set_volume_space(5 * GIB, 1000 * GIB);

    fx.storage.enforce_build_budget().await;

    assert_eq!(fx.scanner.moved(), vec![target(&fx, "a"), target(&fx, "b")]);
}

#[tokio::test]
async fn a_low_disk_with_nothing_to_free_is_reported_once() {
    let fx = fx().await;
    fx.spawn_agent("lead", "lead", AgentKind::Coordinator, PermissionMode::Auto)
        .await
        .unwrap();
    budget(&fx, 500 * GIB).await;
    planted(&fx, &[]).await;
    fx.scanner.set_volume_space(10 * GIB, 1000 * GIB);

    fx.storage.enforce_build_budget().await;
    fx.storage.enforce_build_budget().await;
    assert_eq!(fx.deliverer.recorded().len(), 1);

    fx.scanner.set_volume_space(500 * GIB, 1000 * GIB);
    fx.storage.enforce_build_budget().await;
    fx.scanner.set_volume_space(10 * GIB, 1000 * GIB);
    fx.storage.enforce_build_budget().await;
    assert_eq!(fx.deliverer.recorded().len(), 2);
}

#[tokio::test]
async fn starting_a_command_frees_room_first() {
    let fx = fx().await;
    budget(&fx, 1).await;
    planted(&fx, &[("idle", 1)]).await;
    let (commands, _) = fx.commands_with(FakeProcessScript::hanging(1));

    run_in(&fx, &commands, "building").await;

    assert_eq!(fx.scanner.moved(), vec![target(&fx, "idle")]);
}

#[tokio::test]
async fn the_default_budget_follows_the_disk_and_zero_is_refused() {
    let fx = fx().await;
    fx.storage
        .bind_build_budget_store(Arc::new(FakeSettingsRepo::new()));

    let output = fx.storage.build_output(fx.project.id()).await;

    assert!(output.budget_is_default);
    assert_eq!(output.budget_bytes, 20 * GIB);
    assert!(fx.storage.set_build_budget(Some(0)).await.is_err());
    fx.storage.set_build_budget(Some(GIB)).await.unwrap();
    let output = fx.storage.build_output(fx.project.id()).await;
    assert_eq!(output.budget_bytes, GIB);
}

struct Serving(std::collections::HashSet<kas_domain::AgentId>);

impl kas_app::ServingAgents for Serving {
    fn serving_agents(&self) -> std::collections::HashSet<kas_domain::AgentId> {
        self.0.clone()
    }
}

#[tokio::test]
async fn a_running_server_protects_its_agents_worktree() {
    let fx = fx().await;
    let agent = agent_in(&fx, "preview").await;
    budget(&fx, 1).await;
    planted(&fx, &[("preview", 1)]).await;
    let serving = Arc::new(Serving([agent.id()].into()));
    let weak = Arc::downgrade(&serving);
    fx.storage.bind_serving_agents(weak);

    assert_eq!(fx.storage.enforce_build_budget().await, 0);
    assert_eq!(fx.scanner.moved(), NOTHING);
}

#[tokio::test]
async fn compiler_output_goes_before_dependencies_and_the_agent_is_told_once() {
    let fx = fx().await;
    let agent = agent_in(&fx, "one").await;
    budget(&fx, 40 * GIB).await;
    std::fs::create_dir_all(worktree(&fx, "one")).unwrap();
    let mut planted = node(&fx, "one", 2);
    planted.children.insert(
        0,
        scanned(
            StorageItemKind::Cache,
            "worktrees/one/node_modules",
            worktree(&fx, "one").join("node_modules"),
            30 * GIB,
        ),
    );
    fx.plant(vec![planted]);
    fx.scan().await;

    fx.storage.enforce_build_budget().await;

    assert_eq!(fx.scanner.moved(), vec![target(&fx, "one")]);
    let note = fx.storage.take_build_note(agent.id()).unwrap();
    assert!(note.contains("target"), "{note}");
    assert!(fx.storage.take_build_note(agent.id()).is_none());
    assert!(fx.deliverer.recorded().is_empty(), "the agent is not woken");
}
