use super::support::{
    attach_plans, create_task, extra_project, link_plan, pack_fx, save_node, save_phase,
    spec_with_files, task_text,
};
use kas_app::ports::PlanRepo;
use kas_domain::PackSectionKind;

#[tokio::test]
async fn task_section_lists_nodes_and_phase_goal() {
    let mut fx = pack_fx().await;
    attach_plans(&mut fx);
    let first = save_node(&fx, fx.project, "Login form", "collect credentials").await;
    let second = save_node(&fx, fx.project, "Session store", "keep the token").await;
    let phase = save_phase(&fx, fx.project, "Auth", "users can sign in").await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let task = link_plan(&fx, task, vec![first.id(), second.id()], Some(phase.id())).await;
    let pack = fx.context.build(task.id(), None).await.expect("pack");
    let text = task_text(&pack);
    assert!(text.contains("Login form"), "{text}");
    assert!(text.contains("Session store"), "{text}");
    assert!(text.contains("users can sign in"), "{text}");
}

#[tokio::test]
async fn missing_plan_links_are_skipped() {
    let mut fx = pack_fx().await;
    attach_plans(&mut fx);
    let kept = save_node(&fx, fx.project, "Kept node", "still here").await;
    let gone = save_node(&fx, fx.project, "Gone node", "deleted later").await;
    let phase = save_phase(&fx, fx.project, "Gone phase", "deleted goal").await;
    fx.plans
        .delete_nodes(fx.project, &[gone.id()])
        .await
        .expect("delete node");
    fx.plans
        .delete_phase(fx.project, phase.id())
        .await
        .expect("delete phase");
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let task = link_plan(&fx, task, vec![kept.id(), gone.id()], Some(phase.id())).await;
    let text = task_text(&fx.context.build(task.id(), None).await.expect("pack"));
    assert!(text.contains("Kept node"), "{text}");
    assert!(!text.contains("Gone node"), "{text}");
    assert!(!text.contains("deleted goal"), "{text}");
}

#[tokio::test]
async fn other_project_node_is_hidden() {
    let mut fx = pack_fx().await;
    attach_plans(&mut fx);
    let other = extra_project(&fx).await;
    let foreign = save_node(&fx, other, "Foreign node", "other project").await;
    let local = save_node(&fx, fx.project, "Local node", "this project").await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let task = link_plan(&fx, task, vec![local.id(), foreign.id()], None).await;
    let text = task_text(&fx.context.build(task.id(), None).await.expect("pack"));
    assert!(text.contains("Local node"), "{text}");
    assert!(!text.contains("Foreign node"), "{text}");
}

#[tokio::test]
async fn small_budget_trims_plan_items() {
    let mut fx = pack_fx().await;
    attach_plans(&mut fx);
    let long = "n".repeat(280);
    let first = save_node(&fx, fx.project, "Wide node A", &long).await;
    let second = save_node(&fx, fx.project, "Wide node B", &long).await;
    let phase = save_phase(&fx, fx.project, "Wide phase", &long).await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let task = link_plan(&fx, task, vec![first.id(), second.id()], Some(phase.id())).await;
    let pack = fx.context.build(task.id(), Some(500)).await.expect("pack");
    assert!(pack.tokens <= pack.budget);
    let task_section = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Task)
        .expect("task");
    assert!(
        task_section.dropped > 0
            || task_section
                .items
                .iter()
                .any(|item| item.text.ends_with('…')),
        "{task_section:?}"
    );
    assert!(pack.render().contains("pack briefing"));
}

#[tokio::test]
async fn packs_omit_plan_items_without_with_plans() {
    let fx = pack_fx().await;
    let node = save_node(&fx, fx.project, "Hidden node", "not wired").await;
    let phase = save_phase(&fx, fx.project, "Hidden phase", "hidden goal").await;
    let task = create_task(&fx, "pack briefing", spec_with_files(&[])).await;
    let task = link_plan(&fx, task, vec![node.id()], Some(phase.id())).await;
    let text = task_text(&fx.context.build(task.id(), None).await.expect("pack"));
    assert!(!text.contains("Hidden node"), "{text}");
    assert!(!text.contains("hidden goal"), "{text}");
}
