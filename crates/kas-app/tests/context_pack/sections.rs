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

#[tokio::test]
async fn named_task_path_limits_the_code_map_to_that_repo() {
    let fx = pack_fx_with_repo().await;
    let frontend = attach_frontend(&fx).await;
    let primary = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("saved")
        .primary_repo()
        .expect("repo")
        .id();
    fx.fakes
        .index_rust_fn(fx.project, primary, "src/lib.rs", "fn alpha()")
        .await
        .expect("primary file");
    fx.fakes
        .index_rust_fn(fx.project, frontend, "src/app.ts", "fn render()")
        .await
        .expect("frontend file");
    let task = create_task(
        &fx,
        "pack frontend",
        spec_with_files(&["frontend:src/app.ts"]),
    )
    .await;
    let pack = fx
        .context
        .build(ProjectScope::Owner, task.id(), None)
        .await
        .expect("pack");
    let code_map = pack
        .sections
        .iter()
        .find(|section| section.kind == PackSectionKind::CodeMap)
        .expect("code map");
    let text = code_map
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("fn render()"), "{text}");
    assert!(!text.contains("fn alpha()"), "{text}");
    assert!(text.contains("frontend:src/app.ts"), "{text}");
}

async fn attach_frontend(fx: &super::support::PackFx) -> kas_domain::RepoId {
    let id = kas_domain::RepoId::from_uuid(uuid::Uuid::from_u128(0x42));
    let mut stored = fx
        .deps
        .projects
        .get(fx.project)
        .await
        .expect("project")
        .expect("saved");
    let frontend = kas_domain::Repo::new(
        id,
        stored.id(),
        kas_domain::RepoName::new("frontend").expect("name"),
        kas_domain::test_support::abs_path("pack-frontend"),
        "main".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut next = stored.repos().to_vec();
    next.push(frontend);
    stored.set_repos(next).expect("repos");
    fx.deps.projects.save(&stored).await.expect("save");
    id
}
