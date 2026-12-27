//! MCP plan tools on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::fixture::{Fixture, create_other_project, fixture};
use crate::common::http::{
    call_combined_as_worker, call_coord_tool, call_worker_tool, post_ok, router_for, tool_names,
};
use crate::common::{INIT_BODY, LIST_BODY};
use kas_domain::PlanNodeKind;
use kas_mcp::ToolsetKind;

async fn plan_overview(fx: &Fixture) -> kas_app::PlanOverview {
    fx.app
        .plan()
        .expect("plan")
        .overview(fx.project_id, None)
        .await
        .expect("overview")
}

async fn node_id_by_title(fx: &Fixture, title: &str) -> String {
    plan_overview(fx)
        .await
        .nodes
        .iter()
        .find(|view| view.node.title() == title)
        .expect("node")
        .node
        .id()
        .to_string()
}

async fn phase_id_by_name(fx: &Fixture, name: &str) -> String {
    plan_overview(fx)
        .await
        .phases
        .iter()
        .find(|view| view.phase.name() == name)
        .expect("phase")
        .phase
        .id()
        .to_string()
}

#[tokio::test]
async fn coordinator_builds_plan_and_reads_overview_and_progress() {
    let fx = fixture("kas-mcp-plan-wt").await;
    let product = call_coord_tool(
        &fx,
        "upsert_plan_node",
        r#"{"kind":"product","title":"Product"}"#,
    )
    .await;
    assert!(product.contains("id="), "{product}");
    let product_id = node_id_by_title(&fx, "Product").await;
    let area = call_coord_tool(
        &fx,
        "upsert_plan_node",
        &format!(r#"{{"kind":"area","title":"Core","parent":"{product_id}"}}"#),
    )
    .await;
    assert!(area.contains("id="), "{area}");
    let area_id = node_id_by_title(&fx, "Core").await;
    let module = call_coord_tool(
        &fx,
        "upsert_plan_node",
        &format!(r#"{{"kind":"module","title":"Plan","parent":"{area_id}"}}"#),
    )
    .await;
    assert!(module.contains("id="), "{module}");
    let module_id = node_id_by_title(&fx, "Plan").await;
    let phase = call_coord_tool(
        &fx,
        "upsert_phase",
        r#"{"name":"Build","goal":"ship the plan","exit_criteria":["tools work"]}"#,
    )
    .await;
    assert!(phase.contains("id="), "{phase}");
    let phase_id = phase_id_by_name(&fx, "Build").await;
    let created = call_coord_tool(
        &fx,
        "create_task",
        &format!(
            r#"{{"title":"Wire tools","role":"server","phase":"{phase_id}","nodes":["{module_id}"],"estimate":"m"}}"#
        ),
    )
    .await;
    assert!(created.contains("created"), "{created}");

    let overview = call_coord_tool(&fx, "get_plan_overview", "{}").await;
    assert!(overview.contains("Product [product]"), "{overview}");
    assert!(overview.contains("Core [area]"), "{overview}");
    assert!(overview.contains("Plan [module]"), "{overview}");
    assert!(overview.contains('%'), "{overview}");
    assert!(overview.contains("Phase 1: Build"), "{overview}");
    assert!(overview.contains("Product:"), "{overview}");

    let progress = call_coord_tool(&fx, "get_progress", "{}").await;
    assert!(progress.contains("P50"), "{progress}");
    assert!(progress.contains("P85"), "{progress}");

    let node = call_coord_tool(&fx, "get_plan_node", &format!(r#"{{"id":"{module_id}"}}"#)).await;
    assert!(node.contains("Plan [module]"), "{node}");
    assert!(node.contains("Wire tools"), "{node}");

    let worker_overview = call_worker_tool(&fx, "get_plan_overview", "{}").await;
    assert!(
        worker_overview.contains("Product [product]"),
        "{worker_overview}"
    );
}

#[tokio::test]
async fn worker_sees_read_tools_and_upsert_is_refused() {
    let fx = fixture("kas-mcp-plan-worker").await;
    let worker = router_for(&fx, ToolsetKind::Worker);
    let _ = post_ok(worker.clone(), "tok-worker", INIT_BODY).await;
    let names = tool_names(&post_ok(worker, "tok-worker", LIST_BODY).await);
    for name in [
        "get_plan_overview",
        "get_plan_node",
        "get_phase",
        "get_progress",
    ] {
        assert!(names.iter().any(|listed| listed == name), "{names:?}");
    }
    assert!(
        !names.iter().any(|listed| listed == "upsert_plan_node"),
        "{names:?}"
    );
    let refused =
        call_combined_as_worker(&fx, "upsert_plan_node", r#"{"kind":"area","title":"Nope"}"#).await;
    assert!(
        refused.contains("coordinator") || refused.contains("refused") || refused.contains("error"),
        "{refused}"
    );
}

/// The id in an `upsert_*` reply.
fn printed_id(reply: &str) -> String {
    assert!(reply.contains("id="), "no id in {reply}");
    reply
        .split("id=")
        .nth(1)
        .and_then(|rest| {
            rest.split(|ch: char| !ch.is_ascii_hexdigit() && ch != '-')
                .next()
        })
        .expect("id")
        .to_owned()
}

/// Ids that start the lines of an overview or progress reply.
fn listed_ids(reply: &str) -> Vec<String> {
    reply
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn every_printed_plan_id_resolves_when_items_are_created_together() {
    let fx = fixture("kas-mcp-plan-same-moment").await;
    let product = r#"{"kind":"product","title":"Product"}"#;
    let root = printed_id(&call_coord_tool(&fx, "upsert_plan_node", product).await);
    let mut nodes = Vec::new();
    let mut phases = Vec::new();
    for name in ["One", "Two", "Three"] {
        let node = format!(r#"{{"kind":"area","title":"{name}","parent":"{root}"}}"#);
        nodes.push(printed_id(
            &call_coord_tool(&fx, "upsert_plan_node", &node).await,
        ));
        let phase = format!(r#"{{"name":"{name}"}}"#);
        phases.push(printed_id(
            &call_coord_tool(&fx, "upsert_phase", &phase).await,
        ));
    }

    let overview = listed_ids(&call_coord_tool(&fx, "get_plan_overview", "{}").await);
    let progress = listed_ids(&call_coord_tool(&fx, "get_progress", "{}").await);
    for id in nodes.iter().chain(&phases) {
        assert!(overview.contains(id), "{id} not in {overview:?}");
    }
    for id in &phases {
        assert!(progress.contains(id), "{id} not in {progress:?}");
    }

    for (id, name) in nodes.iter().zip(["One", "Two", "Three"]) {
        let args = format!(r#"{{"id":"{id}"}}"#);
        let found = call_coord_tool(&fx, "get_plan_node", &args).await;
        assert!(found.contains(&format!("{name} [area]")), "{found}");
    }
    for (id, name) in phases.iter().zip(["One", "Two", "Three"]) {
        let args = format!(r#"{{"id":"{id}"}}"#);
        let found = call_coord_tool(&fx, "get_phase", &args).await;
        assert!(found.contains(&format!(": {name}")), "{found}");
    }
}

#[tokio::test]
async fn plan_id_prefix_is_accepted_and_foreign_node_is_not_found() {
    let fx = fixture("kas-mcp-plan-ids").await;
    let product = call_coord_tool(
        &fx,
        "upsert_plan_node",
        r#"{"kind":"product","title":"Product"}"#,
    )
    .await;
    let short = printed_id(&product)[..8].to_owned();
    let again = call_coord_tool(&fx, "get_plan_node", &format!(r#"{{"id":"{short}"}}"#)).await;
    assert!(again.contains("Product [product]"), "{again}");

    let (_git, other) = create_other_project(&fx).await;
    let plan = fx.app.plan().expect("plan");
    let foreign = plan
        .upsert_node(
            other.id(),
            None,
            kas_domain::NodeInput {
                title: "Other".into(),
                kind: PlanNodeKind::Product,
                parent: None,
                description: "foreign product".into(),
                stack: vec!["mcp".into()],
                paths: Vec::new(),
                decisions: Vec::new(),
                repo: None,
                order: Some(0),
            },
        )
        .await
        .expect("foreign");
    let missing = call_coord_tool(
        &fx,
        "get_plan_node",
        &format!(r#"{{"id":"{}"}}"#, foreign.id()),
    )
    .await;
    assert!(missing.contains("not found"), "{missing}");
}
