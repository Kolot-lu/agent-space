//! Contract tests for plan nodes, estimates, roll-up and layout.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use kas_domain::{
    DomainError, Estimate, LayoutOptions, NodeInput, NodeStatus, PhaseId, PlanNode, PlanNodeId,
    PlanNodeKind, PlanPath, ProjectId, Reconciliation, ResumeStatus, RoleName, Task, TaskCommand,
    TaskFacts, TaskId, TaskSize, TaskSpec, TaskStatus, TaskTitle, check_parent, layout_tree,
    rollup_nodes, rollup_phase,
};
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn project() -> ProjectId {
    ProjectId::from_uuid(Uuid::from_u128(1))
}

fn nid(n: u128) -> PlanNodeId {
    PlanNodeId::from_uuid(Uuid::from_u128(n))
}

fn tid(n: u128) -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(n))
}

fn now() -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH
}

fn input(kind: PlanNodeKind, parent: Option<PlanNodeId>, title: &str) -> NodeInput {
    NodeInput {
        parent,
        kind,
        title: title.into(),
        description: String::new(),
        stack: Vec::new(),
        paths: Vec::new(),
        decisions: Vec::new(),
        repo: None,
        order: None,
    }
}

fn node(id: u128, kind: PlanNodeKind, parent: Option<u128>, title: &str, order: u32) -> PlanNode {
    PlanNode::new(
        nid(id),
        project(),
        input(kind, parent.map(nid), title),
        order,
        now(),
    )
    .expect("node")
}

fn sample_tree() -> Vec<PlanNode> {
    vec![
        node(1, PlanNodeKind::Product, None, "Product", 0),
        node(2, PlanNodeKind::Area, Some(1), "A", 0),
        node(3, PlanNodeKind::Area, Some(1), "B", 1),
        node(4, PlanNodeKind::Feature, Some(2), "a1", 0),
        node(5, PlanNodeKind::Feature, Some(2), "a2", 1),
    ]
}

fn assert_status(
    rolled: &HashMap<PlanNodeId, kas_domain::Progress>,
    ids: &[u128],
    status: NodeStatus,
) {
    for id in ids {
        assert_eq!(rolled.get(&nid(*id)).expect("node").status, status);
    }
}

fn facts(
    id: u128,
    status: TaskStatus,
    hours: f64,
    nodes: &[u128],
    phase: Option<PhaseId>,
) -> TaskFacts {
    TaskFacts {
        id: tid(id),
        status,
        estimate_hours: hours,
        nodes: nodes.iter().copied().map(nid).collect(),
        phase,
    }
}

fn progress_map(
    nodes: &[PlanNode],
    tasks: &[TaskFacts],
) -> HashMap<PlanNodeId, kas_domain::Progress> {
    rollup_nodes(nodes, tasks)
}

#[test]
fn check_parent_table() {
    let cases: &[(PlanNodeKind, Option<PlanNodeKind>, bool)] = &[
        (PlanNodeKind::Product, Some(PlanNodeKind::Product), false),
        (PlanNodeKind::Area, None, false),
        (PlanNodeKind::Module, Some(PlanNodeKind::Product), true),
        (PlanNodeKind::Area, Some(PlanNodeKind::Module), false),
        (PlanNodeKind::Feature, Some(PlanNodeKind::Feature), true),
        (PlanNodeKind::Product, None, true),
        (PlanNodeKind::Feature, Some(PlanNodeKind::Product), true),
    ];
    for (child, parent, ok) in cases {
        assert_eq!(
            check_parent(*child, *parent).is_ok(),
            *ok,
            "{child:?} under {parent:?}"
        );
    }
}

#[test]
fn plan_node_validation_table_and_update_keeps_identity() {
    let parent = nid(10);
    let mut long_stack = input(PlanNodeKind::Area, Some(parent), "Area");
    long_stack.stack = (0..13).map(|i| format!("s{i}")).collect();
    let cases: &[(&str, NodeInput, bool)] = &[
        (
            "ok title",
            input(PlanNodeKind::Area, Some(parent), "Area"),
            true,
        ),
        (
            "trim title",
            input(PlanNodeKind::Area, Some(parent), "  Area  "),
            true,
        ),
        (
            "empty title",
            input(PlanNodeKind::Area, Some(parent), "   "),
            false,
        ),
        (
            "long title",
            input(PlanNodeKind::Area, Some(parent), &"t".repeat(121)),
            false,
        ),
        ("stack too big", long_stack, false),
        (
            "dotdot path",
            {
                let mut value = input(PlanNodeKind::Area, Some(parent), "Area");
                value.paths = vec![PlanPath {
                    repo: None,
                    path: "crates/../secret".into(),
                }];
                value
            },
            false,
        ),
    ];
    for (name, value, ok) in cases {
        let result = PlanNode::new(nid(2), project(), value.clone(), 0, now());
        assert_eq!(result.is_ok(), *ok, "{name}");
    }

    let mut node = PlanNode::new(
        nid(2),
        project(),
        input(PlanNodeKind::Area, Some(parent), "Area"),
        3,
        now(),
    )
    .expect("create");
    let later = now() + Duration::seconds(5);
    node.update(input(PlanNodeKind::Area, Some(parent), "Renamed"), 4, later)
        .expect("update");
    assert_eq!(node.id(), nid(2));
    assert_eq!(node.project(), project());
    assert_eq!(node.created_at(), now());
    assert_eq!(node.updated_at(), later);
    assert_eq!(node.title(), "Renamed");
    assert_eq!(node.order(), 4);
}

#[test]
fn estimate_serde_hours_and_rejected_bounds() {
    let size = Estimate::Size(TaskSize::M);
    let hours = Estimate::from_hours(3.5).expect("hours");
    assert_eq!(
        serde_json::to_value(size).expect("ser size"),
        serde_json::json!({"size": "m"})
    );
    assert_eq!(
        serde_json::to_value(hours).expect("ser hours"),
        serde_json::json!({"hours": 3.5})
    );
    let back_size: Estimate = serde_json::from_value(serde_json::json!({"size": "m"})).expect("de");
    let back_hours: Estimate =
        serde_json::from_value(serde_json::json!({"hours": 3.5})).expect("de");
    assert_eq!(back_size, size);
    assert_eq!(back_hours, hours);
    assert_eq!(Estimate::Size(TaskSize::S).hours(), 2.0);
    assert_eq!(Estimate::Size(TaskSize::M).hours(), 6.0);
    assert_eq!(Estimate::Size(TaskSize::L).hours(), 16.0);
    assert!(Estimate::from_hours(0.0).is_err());
    assert!(Estimate::from_hours(1001.0).is_err());
    assert!(serde_json::from_value::<Estimate>(serde_json::json!({"hours": 0.0})).is_err());
    assert!(serde_json::from_value::<Estimate>(serde_json::json!({"hours": 1001.0})).is_err());
}

#[test]
fn apply_at_sets_started_and_finished_once() {
    let mut task = Task::new(
        tid(1),
        project(),
        TaskTitle::new("Do the thing").expect("title"),
        TaskSpec::default(),
        RoleName::new("core").expect("role"),
    );
    let t1 = now() + Duration::seconds(1);
    let t2 = now() + Duration::seconds(2);
    let t3 = now() + Duration::seconds(3);
    let t4 = now() + Duration::seconds(4);
    task.apply_at(TaskCommand::Start, t1).expect("start");
    assert_eq!(task.started_at(), Some(t1));
    task.apply_at(TaskCommand::SubmitForReview, t2)
        .expect("review");
    task.apply_at(TaskCommand::RequestChanges, t3)
        .expect("changes");
    assert_eq!(task.status(), &TaskStatus::InProgress);
    assert_eq!(task.started_at(), Some(t1));
    task.apply_at(TaskCommand::SubmitForReview, t3)
        .expect("review again");
    task.apply_at(TaskCommand::Approve, t4).expect("approve");
    assert_eq!(task.finished_at(), Some(t4));
}

#[test]
fn rollup_tree_weights_and_empty_sibling() {
    let nodes = sample_tree();
    let tasks = [
        facts(1, TaskStatus::Done, 2.0, &[4], None),
        facts(2, TaskStatus::InProgress, 16.0, &[5], None),
    ];
    let rolled = progress_map(&nodes, &tasks);
    let a1 = rolled.get(&nid(4)).expect("a1");
    let a2 = rolled.get(&nid(5)).expect("a2");
    let a = rolled.get(&nid(2)).expect("A");
    let b = rolled.get(&nid(3)).expect("B");
    let product = rolled.get(&nid(1)).expect("product");
    assert_eq!(a1.status, NodeStatus::Done);
    assert_eq!(a1.percent, 100);
    assert_eq!(a2.status, NodeStatus::InProgress);
    assert_eq!(a2.percent, 50);
    assert_eq!(a.status, NodeStatus::InProgress);
    assert_eq!(a.percent, 56);
    assert_eq!(b.status, NodeStatus::Empty);
    assert_eq!(b.percent, 0);
    assert_eq!(product.status, NodeStatus::InProgress);
    assert_eq!(product.percent, 56);
}

#[test]
fn rollup_counts_once_blocked_and_unaccepted_mismatch() {
    let mut nodes = sample_tree();
    nodes.pop();
    let shared = [facts(1, TaskStatus::InProgress, 6.0, &[2, 3], None)];
    let rolled = progress_map(&nodes, &shared);
    assert_eq!(rolled.get(&nid(1)).expect("product").tasks_total, 1);

    let blocked = [facts(
        2,
        TaskStatus::Blocked {
            resume_to: ResumeStatus::InProgress,
        },
        6.0,
        &[2],
        None,
    )];
    let rolled = progress_map(&nodes, &blocked);
    assert_status(&rolled, &[1, 2], NodeStatus::NeedsYou);

    nodes[3].set_reconciliation(Some(Reconciliation::MarkedDoneLooksMissing), false, now());
    let done = [facts(3, TaskStatus::Done, 6.0, &[4], None)];
    let rolled = progress_map(&nodes, &done);
    assert_status(&rolled, &[1, 2, 4], NodeStatus::NeedsYou);
}

#[test]
fn rollup_rounding_and_empty_phase() {
    let nodes = [node(1, PlanNodeKind::Product, None, "Product", 0)];
    let tasks = [
        facts(1, TaskStatus::Done, 996.0, &[1], None),
        facts(2, TaskStatus::Todo, 4.0, &[1], None),
    ];
    let rolled = progress_map(&nodes, &tasks);
    let product = rolled.get(&nid(1)).expect("product");
    assert_eq!(product.percent, 99);
    assert_ne!(product.status, NodeStatus::Done);

    let phase = PhaseId::from_uuid(Uuid::from_u128(9));
    let empty = rollup_phase(phase, &tasks);
    assert_eq!(empty.status, NodeStatus::Empty);
    assert_eq!(empty.percent, 0);
}

#[test]
fn layout_tree_is_deterministic_centred_and_collapses() {
    let nodes = sample_tree();
    let opts = LayoutOptions::default();
    let first = layout_tree(&nodes, &[], &opts);
    let mut shuffled = nodes.clone();
    shuffled.reverse();
    let second = layout_tree(&shuffled, &[], &opts);
    assert_eq!(boxes_by_id(&first), boxes_by_id(&second));

    let by_id = boxes_by_id(&first);
    let parent = by_id.get(&nid(2)).expect("A");
    let c1 = by_id.get(&nid(4)).expect("a1");
    let c2 = by_id.get(&nid(5)).expect("a2");
    let parent_center = parent.1 + parent.3 / 2.0;
    let child_mid = f32::midpoint(c1.1 + c1.3 / 2.0, c2.1 + c2.3 / 2.0);
    assert!((parent_center - child_mid).abs() < 0.01);
    assert_eq!(by_id.get(&nid(1)).expect("root").0, 0.0);

    let collapsed = layout_tree(&nodes, &[nid(2)], &opts);
    let collapsed_ids: Vec<PlanNodeId> = collapsed.iter().map(|item| item.id).collect();
    assert!(collapsed_ids.contains(&nid(2)));
    assert!(!collapsed_ids.contains(&nid(4)));
    assert!(!collapsed_ids.contains(&nid(5)));
    assert!(collapsed_ids.contains(&nid(3)));

    for (i, left) in first.iter().enumerate() {
        for right in first.iter().skip(i + 1) {
            assert!(!overlaps(left, right), "boxes overlap");
        }
    }
}

fn boxes_by_id(boxes: &[kas_domain::NodeBox]) -> HashMap<PlanNodeId, (f32, f32, f32, f32)> {
    boxes
        .iter()
        .map(|item| (item.id, (item.x, item.y, item.w, item.h)))
        .collect()
}

fn overlaps(left: &kas_domain::NodeBox, right: &kas_domain::NodeBox) -> bool {
    left.x < right.x + right.w
        && right.x < left.x + left.w
        && left.y < right.y + right.h
        && right.y < left.y + left.h
}

#[test]
fn hours_zero_is_invalid() {
    assert!(matches!(
        Estimate::from_hours(0.0),
        Err(DomainError::Invalid {
            field: "estimate",
            ..
        })
    ));
}

#[test]
fn imported_task_starts_in_given_status_and_moves_only_by_transition() {
    use kas_domain::{
        ProjectId, RoleName, SourceRef, Task, TaskCommand, TaskId, TaskSpec, TaskTitle,
    };
    let source = SourceRef {
        file: "docs/PLAN.md".into(),
        line: 3,
    };
    let build = |status| {
        Task::imported(
            TaskId::from_uuid(uuid::Uuid::from_u128(1)),
            ProjectId::from_uuid(uuid::Uuid::from_u128(2)),
            TaskTitle::new("Imported").expect("title"),
            TaskSpec::default(),
            RoleName::new("core").expect("role"),
            (source.clone(), status),
        )
    };
    let mut done = build(TaskStatus::Done);
    assert_eq!(done.status(), &TaskStatus::Done);
    assert_eq!(done.import_source(), Some(&source));
    assert!(done.started_at().is_none() && done.finished_at().is_none());
    assert!(
        done.apply(TaskCommand::Start).is_err(),
        "no way back from done"
    );
    let mut todo = build(TaskStatus::Todo);
    todo.apply(TaskCommand::Start).expect("start");
    assert_eq!(todo.status(), &TaskStatus::InProgress);
}

#[test]
fn a_cancelled_task_is_neither_work_to_do_nor_work_done() {
    let done = facts(1, TaskStatus::Done, 4.0, &[], None);
    let cancelled = facts(2, TaskStatus::Cancelled, 4.0, &[], None);

    let with_one_done = kas_domain::rollup_all(&[done, cancelled.clone()]);
    let only_cancelled = kas_domain::rollup_all(&[cancelled]);

    assert_eq!((with_one_done.percent, with_one_done.tasks_total), (100, 1));
    assert_eq!(only_cancelled.status, kas_domain::NodeStatus::Empty);
    assert_eq!(only_cancelled.tasks_done, 0);
}
