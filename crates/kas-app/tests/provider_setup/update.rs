//! Update: nothing is downloaded when the latest version is already here.

use super::*;
use kas_app::{Artifact, ProviderSetupStatus, Unpack, Verify};

fn plan_with(id: &ProviderId, version: &str, urls: &[&str]) -> InstallPlan {
    let mut plan = sample_plan(id.clone(), version, "claude");
    plan.artifacts = urls
        .iter()
        .enumerate()
        .map(|(index, url)| Artifact {
            url: (*url).to_owned(),
            size: Some(4),
            verify: Verify::HttpsOnly,
            unpack: Unpack::Executable,
            dest: PathBuf::from(if index == 0 { "claude" } else { "adapter" }),
        })
        .collect();
    plan
}

async fn installed(fixture: &Fixture, plan: InstallPlan) -> ProviderId {
    let id = plan.provider.clone();
    fixture.planner.set_plan(plan);
    fixture.service.install(&id).await.expect("install");
    wait_until(fixture, &id, |status| {
        status.state != ProviderSetupState::Installing
    })
    .await;
    id
}

async fn settled(fixture: &Fixture, id: &ProviderId) -> ProviderSetupStatus {
    wait_until(fixture, id, |status| {
        status.state != ProviderSetupState::Installing
    })
    .await
}

#[tokio::test]
async fn the_latest_version_is_not_downloaded_again() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    let before = fixture.fetcher.fetched();
    assert_eq!(before.len(), 2);
    let events = fixture.bus.published().len();

    let status = fixture.service.update(&claude).await.expect("update");

    assert_ne!(status.state, ProviderSetupState::Installing);
    assert_eq!(fixture.fetcher.fetched(), before);
    assert_eq!(fixture.bus.published().len(), events, "nothing to announce");
    assert!(
        fixture
            .providers_root
            .join("claude")
            .join("2.1.352")
            .is_dir()
    );
    // The slot is free again.
    fixture.service.update(&claude).await.expect("again");
}

#[tokio::test]
async fn a_newer_version_is_installed_and_replaces_the_old_one() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    fixture
        .planner
        .set_plan(plan_with(&claude, "2.1.400", &["a2", "b"]));

    let status = fixture.service.update(&claude).await.expect("update");
    assert_eq!(status.state, ProviderSetupState::Installing);
    settled(&fixture, &claude).await;

    assert_eq!(fixture.fetcher.fetched(), vec!["a", "b", "a2", "b"]);
    assert!(
        !fixture
            .providers_root
            .join("claude")
            .join("2.1.352")
            .exists()
    );
    assert!(
        fixture
            .providers_root
            .join("claude")
            .join("2.1.400")
            .is_dir()
    );
}

#[tokio::test]
async fn a_newer_adapter_alone_is_downloaded() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    fixture
        .planner
        .set_plan(plan_with(&claude, "2.1.352", &["a", "b2"]));

    let status = fixture.service.update(&claude).await.expect("update");
    assert_eq!(status.state, ProviderSetupState::Installing);
    settled(&fixture, &claude).await;

    assert_eq!(fixture.fetcher.fetched(), vec!["a", "b", "a", "b2"]);
}

#[tokio::test]
async fn reinstall_downloads_even_the_latest_version() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    fixture.service.remove(&claude).await.expect("remove");
    fixture.service.install(&claude).await.expect("install");
    settled(&fixture, &claude).await;
    assert_eq!(fixture.fetcher.fetched().len(), 4);

    // And an install over an existing copy fetches too.
    fixture.service.install(&claude).await.expect("install");
    settled(&fixture, &claude).await;
    assert_eq!(fixture.fetcher.fetched().len(), 6);
}

#[tokio::test]
async fn a_copy_from_before_adapters_were_noted_is_checked_by_its_single_download() {
    let fixture = fixture();
    let cursor = installed(
        &fixture,
        plan_with(&provider("cursor"), "2026.1.1-abc", &["c"]),
    )
    .await;
    let dir = fixture.providers_root.join("cursor").join("2026.1.1-abc");
    let entries: Vec<_> = std::fs::read_dir(&dir).expect("dir").flatten().collect();
    for entry in entries {
        if entry.file_name().to_string_lossy().starts_with('.') {
            std::fs::remove_file(entry.path()).expect("remove note");
        }
    }

    let status = fixture.service.update(&cursor).await.expect("update");
    assert_ne!(status.state, ProviderSetupState::Installing);
    assert_eq!(fixture.fetcher.fetched(), vec!["c"]);
}

#[tokio::test]
async fn a_two_part_copy_without_a_note_is_downloaded_once_more() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    let dir = fixture.providers_root.join("claude").join("2.1.352");
    let entries: Vec<_> = std::fs::read_dir(&dir).expect("dir").flatten().collect();
    for entry in entries {
        if entry.file_name().to_string_lossy().starts_with('.') {
            std::fs::remove_file(entry.path()).expect("remove note");
        }
    }

    let status = fixture.service.update(&claude).await.expect("update");
    assert_eq!(status.state, ProviderSetupState::Installing);
    settled(&fixture, &claude).await;
    assert_eq!(fixture.fetcher.fetched().len(), 4);

    // From now on it is known to be current.
    fixture.service.update(&claude).await.expect("update");
    assert_eq!(fixture.fetcher.fetched().len(), 4);
}

#[tokio::test]
async fn a_binary_the_user_chose_is_replaced_by_the_update() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    let _ = choose_binary(&fixture, &claude).await;

    let status = fixture.service.update(&claude).await.expect("update");
    assert_eq!(status.state, ProviderSetupState::Installing);
    settled(&fixture, &claude).await;
    assert_eq!(fixture.fetcher.fetched().len(), 4);
}

#[tokio::test]
async fn a_failed_check_of_the_latest_version_is_reported() {
    let fixture = fixture();
    let claude = installed(
        &fixture,
        plan_with(&provider("claude"), "2.1.352", &["a", "b"]),
    )
    .await;
    fixture.planner.set_error("offline");
    let err = fixture.service.update(&claude).await.expect_err("offline");
    assert!(err.to_string().contains("offline"), "{err}");
    assert_eq!(fixture.fetcher.fetched().len(), 2);
}

fn cursor_plan(version: &str, url: &str) -> InstallPlan {
    let mut plan = plan_with(&provider("cursor"), version, &[url]);
    plan.artifacts[0].dest = PathBuf::from("dist-package/cursor-agent");
    plan.entry = PathBuf::from("dist-package/cursor-agent");
    plan
}

#[tokio::test]
async fn an_install_without_its_entry_fails_and_keeps_what_was_chosen() {
    let fixture = fixture();
    let cursor = provider("cursor");
    let chosen = choose_binary(&fixture, &cursor).await;
    let mut plan = cursor_plan("2026.1.1-abc", "c");
    // The archive puts the script somewhere else than the plan says.
    plan.entry = PathBuf::from("cursor-agent");
    fixture.planner.set_plan(plan);

    fixture.service.install(&cursor).await.expect("start");
    let status = wait_until(&fixture, &cursor, |status| {
        status.state == ProviderSetupState::Problem
    })
    .await;

    let message = status.problem.expect("problem").message;
    assert!(message.contains("cursor-agent"), "{message}");
    assert_eq!(
        fixture
            .settings
            .provider_binary(&cursor)
            .await
            .expect("read"),
        Some(chosen)
    );
    assert!(
        !fixture
            .providers_root
            .join("cursor")
            .join("2026.1.1-abc")
            .exists()
    );
}

#[tokio::test]
async fn an_install_that_left_the_script_in_a_folder_works() {
    let fixture = fixture();
    let cursor = installed(&fixture, cursor_plan("2026.1.1-abc", "c")).await;
    let entry = fixture
        .providers_root
        .join("cursor")
        .join("2026.1.1-abc")
        .join("dist-package")
        .join("cursor-agent");
    assert!(entry.is_file());
    assert_eq!(
        fixture
            .settings
            .provider_binary(&cursor)
            .await
            .expect("read"),
        Some(entry)
    );
}

#[tokio::test]
async fn update_repairs_an_install_that_points_at_a_missing_script() {
    let fixture = fixture();
    let cursor = provider("cursor");
    // What an earlier release left: the files under the archive's top folder, the choice
    // pointing at a script beside it that is not there.
    let version = fixture.providers_root.join("cursor").join("2026.1.1-abc");
    std::fs::create_dir_all(version.join("dist-package")).expect("dir");
    std::fs::write(version.join("dist-package").join("cursor-agent"), b"x").expect("script");
    fixture
        .settings
        .save_provider_binary(&cursor, &version.join("cursor-agent"))
        .await
        .expect("choose");
    fixture.planner.set_plan(cursor_plan("2026.1.1-abc", "c"));

    let status = fixture.service.update(&cursor).await.expect("update");
    assert_eq!(status.state, ProviderSetupState::Installing);
    settled(&fixture, &cursor).await;

    assert_eq!(fixture.fetcher.fetched(), vec!["c"]);
    assert_eq!(
        fixture
            .settings
            .provider_binary(&cursor)
            .await
            .expect("read"),
        Some(version.join("dist-package").join("cursor-agent"))
    );
}
