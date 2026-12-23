//! Daemon-level isolation: agents of project A cannot reach project B.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod agents;
mod commands;
mod fixture;
mod lists;
mod lookup;
mod plan;
mod run;
mod seed;
mod settings;
mod setup;
mod snap;
mod tasks;

use run::run_cases;
use setup::World;

#[tokio::test]
async fn agents_of_a_cannot_reach_project_b() {
    let mut world = Box::pin(World::boot()).await;
    let agents = agents::cases(&world);
    run_cases(&mut world, agents).await;
    let tasks = tasks::cases(&world);
    run_cases(&mut world, tasks).await;
    let commands = commands::cases(&world);
    run_cases(&mut world, commands).await;
    let plan = plan::cases(&world);
    run_cases(&mut world, plan).await;
    let settings = settings::cases(&world);
    run_cases(&mut world, settings).await;
    lists::assert_lists_hide_b(&mut world).await;
    world.stop_heavy().await;
}
