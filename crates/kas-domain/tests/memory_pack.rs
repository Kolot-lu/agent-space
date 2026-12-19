//! Context-pack budgeting and rendering.

use kas_domain::{
    ContextPack, MemoryRecordId, MessageId, PackItem, PackSection, PackSectionKind, PackSource,
    TaskId, fit_pack, tokens,
};
use time::OffsetDateTime;
use uuid::Uuid;

fn task_id() -> TaskId {
    TaskId::from_uuid(Uuid::from_u128(9))
}

fn item(text: &str, source: PackSource) -> PackItem {
    PackItem {
        tokens: tokens::estimate(text),
        text: text.into(),
        source,
    }
}

fn task_section(pack: &ContextPack) -> Option<&PackSection> {
    pack.sections
        .iter()
        .find(|entry| entry.kind == PackSectionKind::Task)
}

fn section(kind: PackSectionKind, items: Vec<PackItem>) -> PackSection {
    let tokens = items.iter().map(|entry| entry.tokens).sum();
    PackSection {
        kind,
        items,
        tokens,
        dropped: 0,
    }
}

fn task_source() -> PackSource {
    PackSource::Task(task_id())
}

#[test]
fn fit_pack_never_exceeds_budget() {
    let mut seed = 1_u32;
    for _ in 0..200 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let budget = 50 + (seed % 400);
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let candidates = random_sections(&mut seed);
        let pack = fit_pack(task_id(), budget, candidates, OffsetDateTime::UNIX_EPOCH);
        let sum: u32 = pack
            .sections
            .iter()
            .flat_map(|entry| entry.items.iter())
            .map(|entry| entry.tokens)
            .sum();
        assert_eq!(pack.tokens, sum);
        assert!(
            pack.tokens <= budget,
            "tokens {} budget {budget}",
            pack.tokens
        );
        assert!(
            pack.sections
                .iter()
                .any(|entry| entry.kind == PackSectionKind::Task)
        );
    }
}

fn random_sections(seed: &mut u32) -> Vec<PackSection> {
    let kinds = [
        PackSectionKind::Task,
        PackSectionKind::Rules,
        PackSectionKind::Messages,
        PackSectionKind::Records,
        PackSectionKind::Overview,
        PackSectionKind::Modules,
        PackSectionKind::CodeMap,
    ];
    kinds
        .iter()
        .map(|kind| {
            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let count = (*seed % 4) as usize;
            let items = (0..count)
                .map(|index| {
                    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let len = 1 + (*seed % 80) as usize;
                    let text = "x".repeat(len);
                    item(
                        &text,
                        if *kind == PackSectionKind::Task {
                            task_source()
                        } else {
                            PackSource::Summary {
                                path: format!("m{index}"),
                            }
                        },
                    )
                })
                .collect();
            section(*kind, items)
        })
        .collect()
}

#[test]
fn fit_pack_truncates_task_with_ellipsis() {
    let long = "task-body-".repeat(40);
    let pack = fit_pack(
        task_id(),
        100,
        vec![section(
            PackSectionKind::Task,
            vec![item(&long, task_source())],
        )],
        OffsetDateTime::UNIX_EPOCH,
    );
    let task = task_section(&pack);
    assert!(task.is_some());
    let Some(task) = task else {
        return;
    };
    assert_ne!(task.items.len(), 0);
    assert!(task.items[0].text.ends_with('…'));
    assert!(pack.tokens <= 100);
    assert!(task.tokens <= 40);
}

#[test]
fn fit_pack_truncates_overflowing_task_item_and_drops_later() {
    let first = "keep-me";
    let second = "overflow-".repeat(40);
    let third = "later";
    let pack = fit_pack(
        task_id(),
        100,
        vec![section(
            PackSectionKind::Task,
            vec![
                item(first, task_source()),
                item(&second, task_source()),
                item(third, task_source()),
            ],
        )],
        OffsetDateTime::UNIX_EPOCH,
    );
    let task = task_section(&pack);
    assert!(task.is_some());
    let Some(task) = task else {
        return;
    };
    assert_eq!(task.items.len(), 2);
    assert_eq!(task.items[0].text, first);
    assert!(task.items[1].text.ends_with('…'));
    assert_eq!(task.dropped, 1);
    assert!(task.tokens <= 40);
}

#[test]
fn fit_pack_skips_big_item_takes_smaller() {
    let pack = fit_pack(
        task_id(),
        100,
        vec![
            section(PackSectionKind::Task, vec![item("task", task_source())]),
            section(
                PackSectionKind::Records,
                vec![
                    item(&"R".repeat(400), PackSource::Summary { path: "big".into() }),
                    item(
                        "small",
                        PackSource::Summary {
                            path: "small".into(),
                        },
                    ),
                ],
            ),
        ],
        OffsetDateTime::UNIX_EPOCH,
    );
    let records = pack
        .sections
        .iter()
        .find(|entry| entry.kind == PackSectionKind::Records);
    assert!(records.is_some());
    let Some(records) = records else {
        return;
    };
    assert_eq!(records.dropped, 1);
    assert_eq!(records.items.len(), 1);
    assert_eq!(records.items[0].text, "small");
}

#[test]
fn fit_pack_caps_rules_and_messages() {
    let budget = 1000;
    let pack = fit_pack(
        task_id(),
        budget,
        vec![
            section(PackSectionKind::Task, vec![item("t", task_source())]),
            section(
                PackSectionKind::Rules,
                vec![
                    item(
                        &"r".repeat(400),
                        PackSource::Record(MemoryRecordId::from_uuid(Uuid::from_u128(1))),
                    ),
                    item(
                        &"s".repeat(400),
                        PackSource::Record(MemoryRecordId::from_uuid(Uuid::from_u128(2))),
                    ),
                ],
            ),
            section(
                PackSectionKind::Messages,
                vec![
                    item(
                        &"m".repeat(400),
                        PackSource::Message(MessageId::from_uuid(Uuid::from_u128(3))),
                    ),
                    item(
                        &"n".repeat(80),
                        PackSource::Message(MessageId::from_uuid(Uuid::from_u128(4))),
                    ),
                ],
            ),
        ],
        OffsetDateTime::UNIX_EPOCH,
    );
    let rules = pack
        .sections
        .iter()
        .find(|entry| entry.kind == PackSectionKind::Rules)
        .map_or(0, |entry| entry.tokens);
    let messages = pack
        .sections
        .iter()
        .find(|entry| entry.kind == PackSectionKind::Messages)
        .map_or(0, |entry| entry.tokens);
    assert!(rules <= budget * 15 / 100);
    assert!(messages <= budget * 10 / 100);
}

#[test]
fn context_pack_render_two_sections() {
    let pack = ContextPack {
        task: task_id(),
        budget: 100,
        tokens: 2,
        sections: vec![
            section(
                PackSectionKind::Task,
                vec![item("Do the work", task_source())],
            ),
            section(
                PackSectionKind::Records,
                vec![item(
                    "Stay small",
                    PackSource::Record(MemoryRecordId::from_uuid(Uuid::nil())),
                )],
            ),
        ],
        notes: Vec::new(),
        built_at: OffsetDateTime::UNIX_EPOCH,
    };
    let expected = format!(
        "## Task\nDo the work\n[task:{}]\n\n## Records\nStay small\n[record:{}]\n",
        task_id(),
        MemoryRecordId::from_uuid(Uuid::nil())
    );
    assert_eq!(pack.render(), expected);
}
