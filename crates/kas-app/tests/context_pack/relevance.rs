//! A project with a Rust and a TypeScript area: the pack follows the task text and role.

use super::support::{PackFx, create_task, owner_pack, pack_fx, save_summary, spec_with_files};
use kas_domain::{ContextPack, PackSectionKind, RoleName, Task, TaskSpec, TaskTitle};

const RUST_FILE: &str = "crates/app/src/merge/queue.rs";
const TS_FILE: &str = "app/src/api/daemon.ts";

async fn two_areas() -> PackFx {
    let fx = pack_fx().await;
    for (path, signature) in [
        (RUST_FILE, "fn merge_branch()"),
        (TS_FILE, "fn createDaemonClient()"),
        ("app/src/api/browse.ts", "fn browseDirs()"),
    ] {
        index(&fx, path, signature).await;
    }
    save_summary(&fx, "crates/app/src/merge", "merge queue card", "a").await;
    save_summary(&fx, "app/src/api", "daemon client card", "b").await;
    fx
}

async fn index(fx: &PackFx, path: &str, signature: &str) {
    let project = fx.deps.projects.get(fx.project).await.expect("project");
    let repo = project.expect("saved").primary_repo().expect("repo").id();
    fx.fakes
        .index_rust_fn(fx.project, repo, path, signature)
        .await
        .expect("index");
}

fn section_text(pack: &ContextPack, kind: PackSectionKind) -> Option<String> {
    let section = pack.sections.iter().find(|section| section.kind == kind)?;
    let lines: Vec<&str> = section
        .items
        .iter()
        .map(|item| item.text.as_str())
        .collect();
    Some(lines.join("\n"))
}

fn about(description: &str) -> TaskSpec {
    TaskSpec {
        description: description.into(),
        ..TaskSpec::default()
    }
}

#[tokio::test]
async fn task_text_picks_the_matching_area() {
    let fx = two_areas().await;
    let task = create_task(&fx, "Merging branches", about("The queue loses a branch.")).await;
    let pack = owner_pack(&fx, task.id(), None).await;
    let code = section_text(&pack, PackSectionKind::CodeMap).expect("code map");
    assert!(code.contains("fn merge_branch()"), "{code}");
    assert!(!code.contains(TS_FILE), "{code}");
    let modules = section_text(&pack, PackSectionKind::Modules).expect("modules");
    assert_eq!(modules, "merge queue card (stale)");
}

#[tokio::test]
async fn unrelated_task_gets_no_modules_or_code_map() {
    let fx = two_areas().await;
    let task = create_task(&fx, "Write release notes", about("Summarize the week.")).await;
    let pack = owner_pack(&fx, task.id(), None).await;
    assert_eq!(section_text(&pack, PackSectionKind::Modules), None);
    assert_eq!(section_text(&pack, PackSectionKind::CodeMap), None);
}

#[tokio::test]
async fn core_and_ui_tasks_start_in_their_own_area() {
    let fx = two_areas().await;
    for (role, file) in [("core", RUST_FILE), ("ui", TS_FILE)] {
        role_task(&fx, role, "Earlier work", spec_with_files(&[file])).await;
    }
    for (role, file) in [("core", RUST_FILE), ("ui", TS_FILE)] {
        let task = role_task(&fx, role, "Daemon merge", about("")).await;
        let pack = owner_pack(&fx, task.id(), None).await;
        let code = section_text(&pack, PackSectionKind::CodeMap).expect("code map");
        assert!(code.starts_with(file), "{role}: {code}");
    }
}

#[tokio::test]
async fn mod_lines_and_tests_come_after_real_code() {
    let fx = two_areas().await;
    for (path, signature) in [
        (
            "crates/app/tests/merge_branch.rs",
            "fn merge_branch_queue()",
        ),
        ("crates/app/src/merge/tests.rs", "fn merge_branch_case()"),
    ] {
        index(&fx, path, signature).await;
    }
    let task = create_task(&fx, "Merging branches", about("")).await;
    let pack = owner_pack(&fx, task.id(), None).await;
    let code = section_text(&pack, PackSectionKind::CodeMap).expect("code map");
    assert!(code.starts_with(RUST_FILE), "{code}");
}

async fn role_task(fx: &PackFx, role: &str, title: &str, spec: TaskSpec) -> Task {
    fx.tasks
        .create(
            fx.project,
            TaskTitle::new(title).expect("title"),
            spec,
            RoleName::new(role).expect("role"),
        )
        .await
        .expect("task")
}

#[tokio::test]
async fn overview_of_one_folder_is_left_out() {
    let fx = two_areas().await;
    save_summary(&fx, "", "This module is the app's client layer.", "c").await;
    let task = create_task(&fx, "Merging branches", about("")).await;
    let pack = owner_pack(&fx, task.id(), None).await;
    assert_eq!(section_text(&pack, PackSectionKind::Overview), None);
    assert!(
        pack.notes
            .iter()
            .any(|note| note.contains("only covers app/")),
        "{:?}",
        pack.notes
    );
    save_summary(&fx, "", "Rust crates plus the desktop app.", "d").await;
    let pack = owner_pack(&fx, task.id(), None).await;
    assert!(section_text(&pack, PackSectionKind::Overview).is_some());
}
