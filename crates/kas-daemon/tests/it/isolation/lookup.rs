//! Owner UI lookups used while seeding the isolation world.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::setup::{World, parse_id};
use crate::common::list_agents;
use kas_protocol::{Agent, AgentStatus, Command, CommandOutput, ProjectId};
use serde_json::json;
use std::time::Duration;

pub(crate) async fn wait_idle(world: &mut World, project: &ProjectId, agent: &Agent) {
    for _ in 0..50 {
        let req = world.next_req();
        let agents = list_agents(&mut world.ws, project, req, &mut world.backlog).await;
        if agents
            .iter()
            .any(|item| item.id == agent.id && matches!(item.status, AgentStatus::Idle))
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("agent {} did not become idle", agent.id);
}

pub(crate) async fn seed_b_commands(world: &mut World) {
    let token = world.b.coord_token.clone();
    world
        .mcp_ok(
            &token,
            "set_command_limits",
            // Only the cap may hold runs back: busy CI machines must not queue the first run.
            json!({
                "heavy_cap": 1,
                "min_ram_available_percent": 2,
                "act_ram_percent": 99,
                "max_cpu_percent": 100,
            }),
        )
        .await;
    world.running = run_heavy(world, "sleep 90").await;
    wait_status(world, &world.running.clone(), "running").await;
    world.queued = run_heavy(world, "sleep 91").await;
    wait_status(world, &world.queued.clone(), "queued").await;
}

async fn run_heavy(world: &World, program: &str) -> String {
    let argv: Vec<&str> = program.split_whitespace().collect();
    let text = world
        .mcp_ok(
            &world.b.worker_token,
            "run_command",
            json!({
                "argv": argv,
                "cwd": world.b.root,
                "class": "test",
                "wait": "detached",
            }),
        )
        .await;
    parse_id(&text)
}

async fn wait_status(world: &World, id: &str, needle: &str) {
    let token = world.b.coord_token.clone();
    for _ in 0..150 {
        let text = world
            .mcp_ok(&token, "command_status", json!({"id": id}))
            .await;
        if text.contains(needle) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("command {id} did not reach {needle}");
}

pub(crate) async fn latest_message(world: &mut World) -> String {
    match world
        .ui(Command::ListMessages {
            project: world.b.project.clone(),
            limit: 20,
        })
        .await
    {
        CommandOutput::Messages { messages } => messages
            .into_iter()
            .find(|message| message.subject == "beta-note")
            .expect("seeded message")
            .id
            .as_str()
            .to_owned(),
        other => panic!("expected Messages, got {other:?}"),
    }
}

pub(crate) async fn latest_changeset(world: &mut World, reason: &str) -> String {
    match world
        .ui(Command::ListChangesets {
            project: world.b.project.clone(),
            open_only: false,
            limit: 20,
        })
        .await
    {
        CommandOutput::Changesets { changesets } => changesets
            .into_iter()
            .find(|sheet| sheet.reason == reason)
            .expect("changeset")
            .id
            .as_str()
            .to_owned(),
        other => panic!("expected Changesets, got {other:?}"),
    }
}

pub(crate) async fn plan_ids(world: &mut World) -> (String, String) {
    match world
        .ui(Command::GetPlanOverview {
            project_id: world.b.project.clone(),
            depth: None,
        })
        .await
    {
        CommandOutput::PlanOverview { overview } => {
            let node = overview
                .nodes
                .iter()
                .find(|view| view.node.title == "BetaProduct")
                .expect("beta product")
                .node
                .id
                .as_str()
                .to_owned();
            let phase = overview
                .phases
                .first()
                .map_or_else(String::new, |view| view.phase.id.as_str().to_owned());
            (node, phase)
        }
        other => panic!("expected PlanOverview, got {other:?}"),
    }
}

pub(crate) fn question_id(text: &str) -> String {
    text.split_whitespace()
        .nth(1)
        .expect("question id")
        .to_owned()
}

pub(crate) async fn alpha_node(world: &mut World) -> String {
    match world
        .ui(Command::GetPlanOverview {
            project_id: world.a.project.clone(),
            depth: None,
        })
        .await
    {
        CommandOutput::PlanOverview { overview } => overview
            .nodes
            .iter()
            .find(|view| view.node.title == "AlphaProduct")
            .expect("alpha product")
            .node
            .id
            .as_str()
            .to_owned(),
        other => panic!("expected PlanOverview, got {other:?}"),
    }
}
