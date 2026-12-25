//! Secrets offers, the project icon, automatic runs, last run and the stored note.

use super::onboard_sheet;
use super::support::{Fx, SECRET, empty_findings, env_file, fixture, seed_findings};
use kas_app::ports::FeedRepo;
use kas_domain::{
    ChangeAuthor, ChangeKind, EnvSkipReason, IconFormat, IconFound, ItemStatus, ProjectIcon,
};

fn seed_env(fx: &Fx) {
    fx.env_files
        .put(&fx.path_a, ".env", &format!("API_TOKEN={SECRET}\n"), false);
    let mut first = empty_findings(&fx.path_a);
    first.env_files = vec![
        env_file(".env", "default", false, &["API_TOKEN"]),
        env_file(".env.example", "default", true, &["SKIP_ME"]),
        env_file(".env.bad", "default", false, &["bad-key"]),
    ];
    seed_findings(fx, first);
}

#[tokio::test]
async fn env_files_say_why_they_are_not_offered_and_imported_keys_are_skipped() {
    let fx = fixture().await;
    seed_env(&fx);
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("onboard");
    let files = &run.findings[0].1.env_files;
    assert!(files[0].offered && files[0].skip_reason.is_none());
    assert_eq!(files[1].skip_reason, Some(EnvSkipReason::Example));
    assert_eq!(files[2].skip_reason, Some(EnvSkipReason::InvalidKeys));
    let note = fx.notes.recorded().last().cloned().expect("note").1;
    assert!(note.contains(":.env — 1 keys offered for import"));
    assert!(note.contains(":.env.example — not offered (example file)"));
    assert!(!note.contains(SECRET));
    let waiting = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("waiting");
    assert!(waiting.findings[0].1.env_files[0].offered);
    let import = run_import_index(&fx, run.id).await;
    fx.changesets
        .approve(fx.project, run.id, Some(import))
        .await
        .expect("approve");
    let again = fx
        .service
        .onboard(fx.project, ChangeAuthor::User)
        .await
        .expect("again");
    let files = &again.findings[0].1.env_files;
    assert_eq!(files[0].skip_reason, Some(EnvSkipReason::AlreadyImported));
    let sheet = fx
        .changesets
        .get(fx.project, again.id)
        .await
        .expect("sheet");
    assert!(
        !sheet
            .items()
            .iter()
            .any(|item| matches!(item.kind(), ChangeKind::ImportSecrets { .. }))
    );
}

async fn run_import_index(fx: &Fx, id: kas_domain::ChangesetId) -> u16 {
    let sheet = fx.changesets.get(fx.project, id).await.expect("sheet");
    let item = sheet
        .items()
        .iter()
        .find(|item| matches!(item.kind(), ChangeKind::ImportSecrets { .. }))
        .expect("import item");
    assert!(matches!(item.status(), ItemStatus::Pending));
    item.index()
}

fn seed_icon(fx: &Fx) {
    let dir = fx.path_a.join("assets");
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("logo.png"), b"png-bytes").expect("write");
    let mut first = empty_findings(&fx.path_a);
    first.icons = vec![
        IconFound {
            path: "assets/logo.svg".into(),
            format: IconFormat::Svg,
            size: 10,
            score: 95,
        },
        IconFound {
            path: "assets/logo.png".into(),
            format: IconFormat::Png,
            size: 9,
            score: 95,
        },
    ];
    seed_findings(fx, first);
}

async fn project_icon(fx: &Fx) -> ProjectIcon {
    kas_app::ProjectService::new(fx.deps.clone())
        .get(fx.project)
        .await
        .expect("project")
        .icon()
        .clone()
}

#[tokio::test]
async fn usable_logo_becomes_the_icon_and_undo_restores_the_monogram() {
    let fx = fixture().await;
    seed_icon(&fx);
    let sheet = onboard_sheet(&fx).await;
    let item = sheet
        .items()
        .iter()
        .find(|item| matches!(item.kind(), ChangeKind::SetProjectIcon { .. }))
        .expect("icon item");
    assert!(matches!(item.status(), ItemStatus::Applied));
    assert!(matches!(project_icon(&fx).await, ProjectIcon::Image { .. }));
    let note = fx.notes.recorded().last().cloned().expect("note").1;
    assert!(note.contains(":assets/logo.png (the user can undo it; keep it"));
    assert!(note.contains(":assets/logo.svg found but not usable (svg; only PNG/JPEG)"));
    fx.changesets
        .undo(fx.project, sheet.id(), Some(item.index()))
        .await
        .expect("undo");
    assert_eq!(project_icon(&fx).await, ProjectIcon::Monogram);
}

#[tokio::test]
async fn icon_is_not_proposed_when_identity_edits_are_off_or_the_icon_is_custom() {
    let fx = fixture().await;
    seed_icon(&fx);
    let projects = kas_app::ProjectService::new(fx.deps.clone());
    projects
        .set_coordinator_can_edit_identity(fx.project, false)
        .await
        .expect("switch");
    assert!(!has_icon_item(&onboard_sheet(&fx).await));
    projects
        .set_coordinator_can_edit_identity(fx.project, true)
        .await
        .expect("switch");
    let custom = ProjectIcon::emoji("🚀", kas_domain::IconColor::Blue).expect("emoji");
    projects
        .update(
            fx.project,
            kas_domain::ProjectPatch {
                name: None,
                description: None,
                icon: Some(custom.clone()),
                storage_path: None,
            },
            kas_app::EditOrigin::User,
        )
        .await
        .expect("custom icon");
    assert!(!has_icon_item(&onboard_sheet(&fx).await));
    assert_eq!(project_icon(&fx).await, custom);
}

fn has_icon_item(sheet: &kas_domain::Changeset) -> bool {
    sheet
        .items()
        .iter()
        .any(|item| matches!(item.kind(), ChangeKind::SetProjectIcon { .. }))
}

#[tokio::test]
async fn run_after_create_onboards_and_records_the_last_run() {
    let fx = fixture().await;
    fx.detector
        .insert(fx.path_a.clone(), empty_findings(&fx.path_a));
    assert_eq!(fx.service.last_run(fx.project).await.expect("none"), None);
    let run = fx.service.run_after_create(fx.project).await.expect("run");
    let sheet = fx.changesets.get(fx.project, run.id).await.expect("sheet");
    assert!(
        sheet
            .reason()
            .contains("automatically after the project was created")
    );
    let last = fx
        .service
        .last_run(fx.project)
        .await
        .expect("last")
        .expect("run");
    assert_eq!(last.changeset, run.id);
    assert_eq!(last.at, fx.deps.clock.now());
    let note = fx.service.latest_note(fx.project).await.expect("note");
    assert!(note.contains(&format!("onboarding {}", run.id)));
    assert!(note.contains("1 repos (1 skipped)"));
    assert!(note.contains("skipped: libs"));
}

#[tokio::test]
async fn failed_automatic_run_posts_a_feed_note_instead_of_failing() {
    let fx = fixture().await;
    assert!(fx.service.run_after_create(fx.project).await.is_none());
    let failed = fx
        .feed
        .list(fx.project, None, 10)
        .await
        .expect("feed")
        .into_iter()
        .filter(|entry| entry.text().starts_with("automatic onboarding failed"))
        .count();
    assert_eq!(failed, 1);
    assert_eq!(fx.service.latest_note(fx.project).await, None);
}
