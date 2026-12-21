use super::support::{built_pack, pack_fx, remember_kind, seed_learning};
use kas_app::ports::SearchIndex;
use kas_domain::{
    Chunk, ChunkSource, MemoryKind, PackSectionKind, PackSource, PlanNodeId, SearchKind, Sender,
};

#[tokio::test]
async fn superseded_record_is_not_in_pack() {
    let fx = pack_fx().await;
    let original = remember_kind(
        &fx,
        MemoryKind::Decision,
        "pack lock",
        "pack briefing oldlock body",
    )
    .await;
    let successor = fx
        .memory
        .supersede(
            fx.project,
            original.id(),
            "pack briefing newlock body".into(),
            Sender::User,
        )
        .await
        .expect("supersede");
    let records = record_ids(&built_pack(&fx, "pack briefing").await);
    assert!(!records.contains(&original.id()), "{records:?}");
    assert!(records.contains(&successor.id()), "{records:?}");
}

#[tokio::test]
async fn retired_record_is_not_in_pack() {
    let fx = pack_fx().await;
    let record = remember_kind(
        &fx,
        MemoryKind::Decision,
        "pack retire",
        "pack briefing retiretoken body",
    )
    .await;
    fx.memory
        .retire(fx.project, record.id())
        .await
        .expect("retire");
    let records = record_ids(&built_pack(&fx, "pack briefing").await);
    assert!(!records.contains(&record.id()), "{records:?}");
}

#[tokio::test]
async fn old_learning_is_excluded_but_recent_one_kept() {
    let fx = pack_fx().await;
    let old = seed_learning(
        &fx,
        "old pack lesson",
        "pack briefing ancient lesson body",
        40,
    )
    .await;
    let recent = seed_learning(&fx, "new pack lesson", "pack briefing fresh lesson body", 5).await;
    let kept = record_ids(&built_pack(&fx, "pack briefing").await);
    assert!(!kept.contains(&old), "{kept:?}");
    assert!(kept.contains(&recent), "{kept:?}");
}

#[tokio::test]
async fn plan_hit_does_not_appear_in_records() {
    let fx = pack_fx().await;
    let plan_id = PlanNodeId::from_uuid(fx.deps.ids.next_uuid());
    fx.fakes
        .search
        .upsert_chunks(
            fx.project,
            &[Chunk {
                key: "plan:node:pack@abcdabcdabcdabcd".into(),
                kind: SearchKind::Plan,
                source: ChunkSource::Plan(kas_domain::PlanRef::Node(plan_id)),
                path: None,
                repo: None,
                title: "pack briefing node".into(),
                text: "pack briefing plan node body".into(),
            }],
        )
        .await
        .expect("plan chunk");
    let pack = built_pack(&fx, "pack briefing").await;
    let records = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Records);
    if let Some(section) = records {
        assert!(
            section
                .items
                .iter()
                .all(|item| !item.text.contains("pack briefing node")),
            "{:?}",
            section.items
        );
    }
}

fn record_ids(pack: &kas_domain::ContextPack) -> Vec<kas_domain::MemoryRecordId> {
    pack.sections
        .iter()
        .filter(|section| section.kind == PackSectionKind::Records)
        .flat_map(|section| section.items.iter())
        .filter_map(|item| match item.source {
            PackSource::Record(id) => Some(id),
            _ => None,
        })
        .collect()
}
