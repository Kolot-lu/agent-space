//! Short text formatting for plan MCP tools.

use super::plan_labels::{
    confidence_label, edge_kind_label, kind_label, status_label, task_status_label,
};
use super::summary::truncate;
use crate::resolve::short_id;
use kas_app::{NodeDetail, NodeView, PhaseDetail, PhaseView, PlanOverview, ProgressReport};
use kas_domain::{Forecast, PlanNodeId, Progress, Task};
use std::collections::HashMap;

/// Indented plan tree, phases block and product forecast line.
#[must_use]
pub(crate) fn format_plan_overview(overview: &PlanOverview) -> String {
    let mut lines = tree_lines(&overview.nodes);
    if lines.is_empty() {
        lines.push("(no plan nodes)".into());
    }
    lines.push(String::new());
    lines.push("Phases".into());
    if overview.phases.is_empty() {
        lines.push("(no phases)".into());
    } else {
        for phase in &overview.phases {
            lines.push(format_phase_line(phase));
        }
    }
    lines.push(format_product_line(
        &overview.product,
        overview.product_forecast.as_ref(),
    ));
    lines.join("\n")
}

/// Node detail: breadcrumb, children, tasks, paths, decisions.
#[must_use]
pub(crate) fn format_plan_node(detail: &NodeDetail) -> String {
    let view = &detail.view;
    let mut lines = vec![format_node_line(0, view)];
    if !detail.breadcrumb.is_empty() {
        let crumbs = detail
            .breadcrumb
            .iter()
            .map(|(id, title)| format!("{} {title}", short_id(*id)))
            .collect::<Vec<_>>()
            .join(" / ");
        lines.push(format!("path: {crumbs}"));
    }
    if !view.node.description().is_empty() {
        lines.push(truncate(view.node.description(), 400));
    }
    if !view.node.paths().is_empty() {
        let paths = view
            .node
            .paths()
            .iter()
            .map(|path| path.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("paths: {paths}"));
    }
    if !detail.decisions.is_empty() {
        let decisions = detail
            .decisions
            .iter()
            .map(|(id, title)| {
                if title.is_empty() {
                    short_id(*id)
                } else {
                    format!("{} {title}", short_id(*id))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("decisions: {decisions}"));
    }
    for child in &detail.children {
        lines.push(format_node_line(1, child));
    }
    for task in &detail.tasks {
        lines.push(format!(
            "  task {} {} {}",
            short_id(task.id),
            task.title,
            task_status_label(&task.status)
        ));
    }
    for edge in &detail.edges {
        lines.push(format!(
            "  {} {} → {}",
            edge_kind_label(edge.kind),
            short_id(edge.from),
            short_id(edge.to)
        ));
    }
    lines.join("\n")
}

/// Phase goal, exit criteria, forecast and tasks.
#[must_use]
pub(crate) fn format_phase(detail: &PhaseDetail) -> String {
    let phase = &detail.view.phase;
    let mut lines = vec![
        format!(
            "id={} Phase {}: {}",
            short_id(phase.id()),
            phase.number(),
            phase.name()
        ),
        format_progress_bits(&detail.view.progress),
    ];
    if !phase.goal().is_empty() {
        lines.push(format!("goal: {}", phase.goal()));
    }
    if !phase.exit_criteria().is_empty() {
        lines.push(format!("exit: {}", phase.exit_criteria().join("; ")));
    }
    if let Some(forecast) = detail.view.forecast {
        lines.push(format_forecast(&forecast));
    }
    for task in &detail.tasks {
        lines.push(format!(
            "  task {} {} {}",
            short_id(task.id()),
            task.title(),
            task_status_label(task.status())
        ));
    }
    lines.join("\n")
}

/// Product and per-phase progress with forecasts.
#[must_use]
pub(crate) fn format_progress(report: &ProgressReport) -> String {
    let mut lines = vec![format_product_line(
        &report.product,
        report.product_forecast.as_ref(),
    )];
    for phase in &report.phases {
        lines.push(format_phase_line(phase));
    }
    lines.join("\n")
}

/// One-line confirmation after `set_task_plan` or `create_task` with plan fields.
#[must_use]
pub(crate) fn format_task_plan(task: &Task) -> String {
    let phase = task.phase_id().map_or_else(|| "-".into(), short_id);
    let nodes = if task.nodes().is_empty() {
        "-".into()
    } else {
        task.nodes()
            .iter()
            .map(|id| short_id(*id))
            .collect::<Vec<_>>()
            .join(",")
    };
    let estimate = task
        .estimate()
        .map_or_else(|| "-".into(), |value| format!("{:.1}h", value.hours()));
    format!(
        "task {} phase={phase} nodes={nodes} estimate={estimate}",
        short_id(task.id())
    )
}

fn tree_lines(nodes: &[NodeView]) -> Vec<String> {
    let by_parent: HashMap<Option<PlanNodeId>, Vec<&NodeView>> = {
        let mut map: HashMap<Option<PlanNodeId>, Vec<&NodeView>> = HashMap::new();
        for view in nodes {
            map.entry(view.node.parent()).or_default().push(view);
        }
        for children in map.values_mut() {
            children.sort_by_key(|view| (view.node.order(), view.node.id()));
        }
        map
    };
    let roots: Vec<&NodeView> = nodes
        .iter()
        .filter(|view| {
            view.node.parent().is_none()
                || !nodes
                    .iter()
                    .any(|other| Some(other.node.id()) == view.node.parent())
        })
        .collect();
    let mut lines = Vec::new();
    let mut ordered = roots;
    ordered.sort_by_key(|view| (view.node.order(), view.node.id()));
    for root in ordered {
        push_tree(&mut lines, root, 0, &by_parent);
    }
    lines
}

fn push_tree(
    lines: &mut Vec<String>,
    view: &NodeView,
    depth: usize,
    by_parent: &HashMap<Option<PlanNodeId>, Vec<&NodeView>>,
) {
    lines.push(format_node_line(depth, view));
    if let Some(children) = by_parent.get(&Some(view.node.id())) {
        for child in children {
            push_tree(lines, child, depth.saturating_add(1), by_parent);
        }
    }
}

fn format_node_line(depth: usize, view: &NodeView) -> String {
    format!(
        "{}{} {} [{}] {}",
        "  ".repeat(depth),
        short_id(view.node.id()),
        view.node.title(),
        kind_label(view.node.kind()),
        format_progress_bits(&view.progress)
    )
}

fn format_phase_line(phase: &PhaseView) -> String {
    let forecast = phase.forecast.as_ref().map_or(String::new(), |value| {
        format!(" ({})", format_forecast(value))
    });
    format!(
        "{} Phase {}: {} — {}%{}",
        short_id(phase.phase.id()),
        phase.phase.number(),
        phase.phase.name(),
        phase.progress.percent,
        forecast
    )
}

fn format_product_line(product: &Progress, forecast: Option<&Forecast>) -> String {
    let extra = forecast.map_or(String::new(), |value| {
        format!(" ({})", format_forecast(value))
    });
    format!(
        "Product: {}% {} ({}/{}){extra}",
        product.percent,
        status_label(product.status),
        product.tasks_done,
        product.tasks_total
    )
}

fn format_progress_bits(progress: &Progress) -> String {
    format!(
        "{}% {} ({}/{})",
        progress.percent,
        status_label(progress.status),
        progress.tasks_done,
        progress.tasks_total
    )
}

fn format_forecast(forecast: &Forecast) -> String {
    format!(
        "P50 {}h, P85 {}h, {}",
        format_hours(forecast.p50_hours),
        format_hours(forecast.p85_hours),
        confidence_label(forecast.confidence)
    )
}

fn format_hours(hours: f64) -> String {
    if (hours - hours.round()).abs() < 1e-6 {
        format!("{:.0}", hours.round())
    } else {
        format!("{hours:.1}")
    }
}
