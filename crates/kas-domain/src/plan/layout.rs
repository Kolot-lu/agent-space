//! Deterministic left-to-right tidy tree layout for the plan canvas.

use super::node::PlanNode;
use crate::PlanNodeId;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use time::OffsetDateTime;

/// Axis-aligned box of one laid-out node, in logical coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NodeBox {
    /// Node that occupies the box.
    pub id: PlanNodeId,
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// Spacing used by [`layout_tree`]. Defaults: 220 × 64, gaps 80 / 16.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutOptions {
    /// Node width.
    pub node_w: f32,
    /// Node height.
    pub node_h: f32,
    /// Horizontal gap between depths.
    pub gap_x: f32,
    /// Vertical gap between stacked leaves.
    pub gap_y: f32,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            node_w: 220.0,
            node_h: 64.0,
            gap_x: 80.0,
            gap_y: 16.0,
        }
    }
}

/// Lays out `nodes` as a left-to-right tidy tree.
///
/// Children of a collapsed node are omitted; the collapsed node itself stays.
/// Same input yields the same boxes, independent of slice order.
#[must_use]
pub fn layout_tree(
    nodes: &[PlanNode],
    collapsed: &[PlanNodeId],
    opts: &LayoutOptions,
) -> Vec<NodeBox> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let collapsed: HashSet<PlanNodeId> = collapsed.iter().copied().collect();
    let by_id: HashMap<PlanNodeId, &PlanNode> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let children = sorted_children(nodes);
    let mut roots: Vec<&PlanNode> = nodes
        .iter()
        .filter(|node| match node.parent() {
            None => true,
            Some(parent) => !by_id.contains_key(&parent),
        })
        .collect();
    roots.sort_by(|left, right| sibling_cmp(left, right));

    let mut boxes = Vec::with_capacity(nodes.len());
    let mut next_y = 0.0_f32;
    for root in roots {
        place(
            root.id(),
            0,
            &children,
            &collapsed,
            opts,
            &mut next_y,
            &mut boxes,
        );
    }
    boxes
}

#[allow(clippy::too_many_arguments)]
fn place(
    id: PlanNodeId,
    depth: u32,
    children: &HashMap<PlanNodeId, Vec<PlanNodeId>>,
    collapsed: &HashSet<PlanNodeId>,
    opts: &LayoutOptions,
    next_y: &mut f32,
    boxes: &mut Vec<NodeBox>,
) -> f32 {
    let visible = if collapsed.contains(&id) {
        Vec::new()
    } else {
        children.get(&id).cloned().unwrap_or_default()
    };

    let y_center = if visible.is_empty() {
        let top = *next_y;
        *next_y += opts.node_h + opts.gap_y;
        top + opts.node_h / 2.0
    } else {
        let mut first = 0.0;
        let mut last = 0.0;
        for (index, child) in visible.iter().enumerate() {
            let center = place(
                *child,
                depth.saturating_add(1),
                children,
                collapsed,
                opts,
                next_y,
                boxes,
            );
            if index == 0 {
                first = center;
            }
            last = center;
        }
        f32::midpoint(first, last)
    };

    boxes.push(NodeBox {
        id,
        x: f32::from(u16::try_from(depth).unwrap_or(u16::MAX)) * (opts.node_w + opts.gap_x),
        y: y_center - opts.node_h / 2.0,
        w: opts.node_w,
        h: opts.node_h,
    });
    y_center
}

fn sorted_children(nodes: &[PlanNode]) -> HashMap<PlanNodeId, Vec<PlanNodeId>> {
    let by_id: HashMap<PlanNodeId, &PlanNode> =
        nodes.iter().map(|node| (node.id(), node)).collect();
    let mut children: HashMap<PlanNodeId, Vec<PlanNodeId>> = HashMap::new();
    for node in nodes {
        if let Some(parent) = node.parent()
            && by_id.contains_key(&parent)
        {
            children.entry(parent).or_default().push(node.id());
        }
    }
    for kids in children.values_mut() {
        kids.sort_by(|left, right| {
            let left_node = by_id.get(left);
            let right_node = by_id.get(right);
            match (left_node, right_node) {
                (Some(a), Some(b)) => sibling_cmp(a, b),
                _ => left.cmp(right),
            }
        });
    }
    children
}

fn sibling_cmp(left: &PlanNode, right: &PlanNode) -> std::cmp::Ordering {
    left.order()
        .cmp(&right.order())
        .then_with(|| created_cmp(left.created_at(), right.created_at()))
        .then_with(|| left.id().cmp(&right.id()))
}

fn created_cmp(left: OffsetDateTime, right: OffsetDateTime) -> std::cmp::Ordering {
    left.cmp(&right)
}
