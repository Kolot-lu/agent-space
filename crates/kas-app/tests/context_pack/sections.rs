use super::support::{
    built_pack, create_task, pack_fx, pack_fx_with_repo, remember_kind, save_summary,
    spec_with_files,
};
use kas_app::ProjectScope;
use kas_domain::{MemoryKind, PackSectionKind};

#[tokio::test]
async fn modules_come_from_task_files() {
    let fx = pack_fx().await;
    save_summary(&fx, "crates/a/src", "crate a module card", "hash-a").await;
    let task = create_task(
        &fx,
        "pack briefing",
        spec_with_files(&["crates/a/src/lib.rs"]),
    )
    .await;
    let pack = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    let modules = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Modules)
        .expect("modules");
    assert!(
        modules
            .items
            .iter()
            .any(|item| item.text.contains("crate a module card")),
        "{:?}",
        modules.items
    );
}

#[tokio::test]
async fn stale_overview_is_marked() {
    let fx = pack_fx_with_repo().await;
    save_summary(&fx, "", "project overview card", "old-hash").await;
    fx.fakes.files.set_tree_hash("", "new-hash");
    let pack = built_pack(&fx, "pack briefing").await;
    let overview = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::Overview)
        .expect("overview");
    assert!(
        overview
            .items
            .iter()
            .any(|item| item.text.contains("(stale)")),
        "{:?}",
        overview.items
    );
}

#[tokio::test]
async fn render_lists_source_ids() {
    let fx = pack_fx().await;
    remember_kind(
        &fx,
        MemoryKind::Fact,
        "pack briefing fact",
        "pack briefing lives in this fact body",
    )
    .await;
    let rendered = built_pack(&fx, "pack briefing").await.render();
    assert!(rendered.contains("[task:"), "{rendered}");
    assert!(rendered.contains("[record:"), "{rendered}");
}
