//! Seeds project B (and A's own task/question) through MCP and the owner UI.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use super::lookup::{
    alpha_node, latest_changeset, latest_message, plan_ids, question_id, seed_b_commands, wait_idle,
};
use super::setup::{World, parse_id};
use crate::common::{is_pending, send_input_done, wait_permission_saved};
use kas_protocol::{Command, CommandOutput, MemoryRecordId, SecretScopeDto, SensitiveString};
use serde_json::json;

const PERMISSION_PROMPT: &str = "request-tool-permission";

/// Fills B with one of each isolated entity, plus A's own task and question.
pub(crate) async fn seed_world(world: &mut World) {
    seed_a_own(world).await;
    seed_b_work(world).await;
    seed_b_settings(world).await;
    seed_b_commands(world).await;
}

async fn seed_a_own(world: &mut World) {
    let token = world.a.coord_token.clone();
    let created = world
        .mcp_ok(
            &token,
            "create_task",
            json!({"title": "Own work", "role": "core", "description": "stay local"}),
        )
        .await;
    world.a_task = parse_id(&created);
    world
        .mcp_ok(
            &token,
            "assign_task",
            json!({"task": world.a_task, "agent": world.a.worker.id.as_str()}),
        )
        .await;
    wait_idle(world, &world.a.project.clone(), &world.a.worker.clone()).await;
    world
        .mcp_ok(
            &token,
            "upsert_plan_node",
            json!({"kind": "product", "title": "AlphaProduct"}),
        )
        .await;
    world.a_node = alpha_node(world).await;
    let asked = world
        .mcp_ok(
            &world.a.worker_token.clone(),
            "ask_coordinator",
            json!({"question": "alpha question"}),
        )
        .await;
    world.a_question = question_id(&asked);
}

async fn seed_b_work(world: &mut World) {
    let token = world.b.coord_token.clone();
    let created = world
        .mcp_ok(
            &token,
            "create_task",
            json!({"title": "Beta work", "role": "core", "description": "keep hidden"}),
        )
        .await;
    world.task = parse_id(&created);
    world
        .mcp_ok(
            &token,
            "assign_task",
            json!({"task": world.task, "agent": world.b.worker.id.as_str()}),
        )
        .await;
    wait_idle(world, &world.b.project.clone(), &world.b.worker.clone()).await;
    world
        .mcp_ok(
            &token,
            "send_message",
            json!({
                "to": world.b.worker.id.as_str(),
                "kind": "note",
                "subject": "beta-note",
                "body": "hidden",
            }),
        )
        .await;
    world.message = latest_message(world).await;
    wait_idle(world, &world.b.project.clone(), &world.b.worker.clone()).await;
    let asked = world
        .mcp_ok(
            &world.b.worker_token.clone(),
            "ask_coordinator",
            json!({"question": "beta question"}),
        )
        .await;
    world.question = question_id(&asked);
    seed_permission(world).await;
    seed_secret_and_file(world).await;
}

async fn seed_permission(world: &mut World) {
    let req = world.next_req();
    send_input_done(
        &mut world.ws,
        &world.b.worker,
        PERMISSION_PROMPT,
        req,
        &mut world.backlog,
    )
    .await;
    let pending = wait_permission_saved(&mut world.ws, &mut world.backlog, |request| {
        request.agent_id == world.b.worker.id && is_pending(&request.status)
    })
    .await;
    pending.id.as_str().clone_into(&mut world.permission);
}

async fn seed_secret_and_file(world: &mut World) {
    match world
        .ui(Command::CreateSecret {
            project: world.b.project.clone(),
            name: "BETA_TOKEN".into(),
            description: "beta only".into(),
            scope: SecretScopeDto::Project,
            env: "default".into(),
            value: SensitiveString::new("beta-secret-value"),
            roles: None,
        })
        .await
    {
        CommandOutput::Secret { secret } => secret.id.as_str().clone_into(&mut world.secret),
        other => panic!("expected Secret, got {other:?}"),
    }
    match world
        .ui(Command::AddAttachment {
            project: world.b.project.clone(),
            name: "beta.txt".into(),
            mime: Some("text/plain".into()),
            data_base64: SensitiveString::new("YmV0YQ=="),
        })
        .await
    {
        CommandOutput::Attachment { attachment } => {
            attachment.id.as_str().clone_into(&mut world.attachment);
        }
        other => panic!("expected Attachment, got {other:?}"),
    }
}

async fn seed_b_settings(world: &mut World) {
    let token = world.b.coord_token.clone();
    world
        .mcp_ok(
            &token,
            "upsert_plan_node",
            json!({"kind": "product", "title": "BetaProduct"}),
        )
        .await;
    let overview = plan_ids(world).await;
    world.node = overview.0;
    world
        .mcp_ok(
            &token,
            "upsert_phase",
            json!({"name": "BetaPhase", "goal": "hide"}),
        )
        .await;
    world.phase = plan_ids(world).await.1;
    world
        .mcp_ok(
            &token,
            "remember",
            json!({"kind": "decision", "title": "BetaDecision", "body": "keep"}),
        )
        .await
        .trim()
        .clone_into(&mut world.record);
    let proposed = world
        .mcp_ok(
            &token,
            "propose_rule",
            json!({"text": "Beta rule stays in beta.", "scope": "project"}),
        )
        .await;
    proposed
        .split_whitespace()
        .next()
        .expect("rule id")
        .clone_into(&mut world.rule);
    match world
        .ui(Command::ApproveRule {
            project_id: world.b.project.clone(),
            rule_id: MemoryRecordId::new(&world.rule),
            edit: None,
        })
        .await
    {
        CommandOutput::Rule { .. } => {}
        other => panic!("expected Rule, got {other:?}"),
    }
    world
        .mcp_ok(
            &token,
            "propose_settings_change",
            json!({
                "reason": "beta role model",
                "items": [{
                    "type": "set_role_model",
                    "role": "core",
                    "choice": {"provider": "fake", "model": "fake-model"},
                }],
            }),
        )
        .await;
    world.changeset = latest_changeset(world, "beta role model").await;
    let onboarded = world.mcp_ok(&token, "onboard_project", json!({})).await;
    onboarded
        .split_whitespace()
        .nth(1)
        .expect("onboarding id")
        .trim_end_matches(':')
        .clone_into(&mut world.findings);
}
