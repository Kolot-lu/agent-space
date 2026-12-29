//! A card with a problem says what fixes it: a typed kind the app does not have to guess.

use super::*;
use kas_app::{Artifact, Unpack, Verify};

const SPAWN_NOT_FOUND: &str = "runtime error: spawn login: runtime error: spawn process: No such file or directory (os error 2)";

const BOTH: [&str; 2] = ["claude", "cursor"];

fn display(id: &str) -> &'static str {
    if id == "claude" {
        "Claude Code"
    } else {
        "Cursor Agent"
    }
}

async fn fix_of(fixture: &Fixture, id: &ProviderId) -> SetupFix {
    let status = fixture.service.status(id).await.expect("status");
    assert_eq!(status.state, ProviderSetupState::Problem);
    status.problem.expect("problem").fix
}

/// Chooses a program KAS installed (`managed`) or one the user has, and returns its path.
async fn choose(fixture: &Fixture, id: &ProviderId, managed: bool) -> PathBuf {
    if !managed {
        return choose_binary(fixture, id).await;
    }
    let path = fixture
        .providers_root
        .join(id.as_str())
        .join("1.0.0")
        .join(id.as_str());
    fixture
        .service
        .use_binary(id, path.clone())
        .await
        .expect("use");
    path
}

fn missing(id: &ProviderId, path: &std::path::Path) -> SetupProblem {
    SetupProblem::program_missing(display(id.as_str()), path)
}

fn broken(id: &ProviderId, path: &std::path::Path) -> SetupProblem {
    SetupProblem::program_broken(display(id.as_str()), path)
}

#[tokio::test]
async fn a_program_kas_manages_is_installed_again() {
    for name in BOTH {
        let fixture = fixture();
        let id = provider(name);
        let path = choose(&fixture, &id, true).await;
        for problem in [missing(&id, &path), broken(&id, &path)] {
            fixture.setup.set_problem(Some(problem));
            assert_eq!(fix_of(&fixture, &id).await, SetupFix::Reinstall, "{name}");
        }
    }
}

#[tokio::test]
async fn a_program_the_user_installed_gets_a_kas_copy_beside_it() {
    for name in BOTH {
        let fixture = fixture();
        let id = provider(name);
        let path = choose(&fixture, &id, false).await;
        for problem in [missing(&id, &path), broken(&id, &path)] {
            fixture.setup.set_problem(Some(problem));
            assert_eq!(fix_of(&fixture, &id).await, SetupFix::InstallCopy, "{name}");
        }
    }
}

#[tokio::test]
async fn another_copy_that_was_found_is_offered_first() {
    for name in BOTH {
        let fixture = fixture();
        let id = provider(name);
        let path = choose(&fixture, &id, false).await;
        let other = PathBuf::from(format!("/usr/local/bin/{name}"));
        fixture.setup.set_found(vec![
            (path.clone(), BinarySource::UserInstall),
            (other.clone(), BinarySource::UserInstall),
        ]);
        fixture.setup.set_problem(Some(missing(&id, &path)));

        let status = fixture.service.status(&id).await.expect("status");

        assert_eq!(
            status.problem.map(|problem| problem.fix),
            Some(SetupFix::UseFound),
            "{name}"
        );
        assert_eq!(status.found, vec![(other, BinarySource::UserInstall)]);
    }
}

#[tokio::test]
async fn a_program_that_runs_but_needs_an_account_stays_a_sign_in_problem() {
    for name in BOTH {
        let fixture = fixture();
        let id = provider(name);
        let _ = choose(&fixture, &id, false).await;
        let status = fixture.service.status(&id).await.expect("status");
        assert_eq!(status.state, ProviderSetupState::NeedsSignIn, "{name}");
        assert_eq!(status.problem, None);
    }
}

#[tokio::test]
async fn a_sign_in_that_cannot_start_the_program_is_routed_by_who_owns_it() {
    for (managed, expected) in [(true, SetupFix::Reinstall), (false, SetupFix::InstallCopy)] {
        for name in BOTH {
            let fixture = fixture();
            let id = provider(name);
            let _ = choose(&fixture, &id, managed).await;
            fixture
                .auth
                .set_start(FakeSignInScript::Error(SPAWN_NOT_FOUND.into()));

            let status = fixture.service.sign_in(&id).await.expect("status");

            assert_eq!(status.state, ProviderSetupState::Problem);
            let problem = status.problem.expect("problem");
            assert_eq!(problem.fix, expected, "{name} managed={managed}");
            assert!(!problem.message.contains("os error"), "{}", problem.message);
            // The fake catalog names a provider by its id.
            assert!(problem.message.contains(name), "{}", problem.message);
            // It stays that way when the status is read again.
            assert_eq!(fix_of(&fixture, &id).await, expected);
        }
    }
}

#[tokio::test]
async fn the_replace_problem_is_kept_when_an_older_sign_in_failure_is_stored() {
    let fixture = fixture();
    let id = provider("cursor");
    let path = choose(&fixture, &id, true).await;
    fixture.auth.set_start(FakeSignInScript::Error(
        "the login page did not answer".into(),
    ));
    fixture.service.sign_in(&id).await.expect("status");
    fixture.setup.set_problem(Some(missing(&id, &path)));

    assert_eq!(fix_of(&fixture, &id).await, SetupFix::Reinstall);
}

async fn cursor_with_chosen_program(fixture: &Fixture) -> ProviderId {
    let cursor = provider("cursor");
    let _ = choose_binary(fixture, &cursor).await;
    cursor
}

#[tokio::test]
async fn another_sign_in_failure_stays_a_sign_in_problem() {
    let fixture = fixture();
    let cursor = cursor_with_chosen_program(&fixture).await;
    fixture.auth.set_start(FakeSignInScript::Error(
        "the login page did not answer".into(),
    ));

    let status = fixture.service.sign_in(&cursor).await.expect("status");

    assert_eq!(status.problem.expect("problem").fix, SetupFix::SignIn);
}

#[tokio::test]
async fn a_sign_in_that_times_out_is_a_sign_in_problem() {
    let fixture = fixture();
    let cursor = cursor_with_chosen_program(&fixture).await;
    fixture.service.sign_in(&cursor).await.expect("start");
    let status = wait_until(&fixture, &cursor, |status| {
        status.state == ProviderSetupState::Problem
    })
    .await;
    assert_eq!(status.problem.expect("problem").fix, SetupFix::SignIn);
}

#[tokio::test]
async fn a_failed_install_is_an_install_problem() {
    let fixture = fixture();
    let cursor = provider("cursor");
    fixture
        .planner
        .set_plan(sample_plan(cursor.clone(), "2026.1.1-abc", "cursor"));
    fixture.fetcher.set_script(FakeFetchScript {
        fail_message: Some("the download stopped".into()),
        ..FakeFetchScript::default()
    });
    fixture.service.install(&cursor).await.expect("start");

    let status = wait_until(&fixture, &cursor, |status| {
        status.state == ProviderSetupState::Problem
    })
    .await;

    assert_eq!(
        status.problem.expect("problem").fix,
        SetupFix::InstallFailed
    );
}

#[tokio::test]
async fn one_update_repairs_a_cursor_install_whose_program_is_gone() {
    let fixture = fixture();
    let cursor = provider("cursor");
    // What an earlier release left: the files under the archive's top folder, the choice
    // pointing at a program beside them that is not there, and a sign-in that failed on it.
    let version = fixture.providers_root.join("cursor").join("2026.1.1-abc");
    std::fs::create_dir_all(version.join("dist-package")).expect("dir");
    std::fs::write(version.join("dist-package").join("cursor-agent"), b"x").expect("script");
    let gone = version.join("cursor-agent");
    fixture
        .settings
        .save_provider_binary(&cursor, &gone)
        .await
        .expect("choose");
    fixture
        .setup
        .set_problem(Some(SetupProblem::program_missing("Cursor Agent", &gone)));
    fixture
        .auth
        .set_start(FakeSignInScript::Error(SPAWN_NOT_FOUND.into()));
    let stuck = fixture.service.sign_in(&cursor).await.expect("sign in");
    assert_eq!(stuck.problem.expect("problem").fix, SetupFix::Reinstall);

    let mut plan = sample_plan(cursor.clone(), "2026.1.1-abc", "cursor");
    plan.artifacts = vec![Artifact {
        url: "c".into(),
        size: Some(4),
        verify: Verify::HttpsOnly,
        unpack: Unpack::Executable,
        dest: PathBuf::from("dist-package/cursor-agent"),
    }];
    plan.entry = PathBuf::from("dist-package/cursor-agent");
    fixture.planner.set_plan(plan);
    // The program is back once the install lands, so the port stops reporting it missing.
    fixture.setup.set_problem(None);
    fixture.service.update(&cursor).await.expect("update");
    let status = wait_until(&fixture, &cursor, |status| {
        status.state != ProviderSetupState::Installing
    })
    .await;

    let entry = version.join("dist-package").join("cursor-agent");
    assert_eq!(status.state, ProviderSetupState::NeedsSignIn);
    assert_eq!(status.problem, None);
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
async fn installing_a_copy_replaces_the_choice_and_leaves_the_users_folder_alone() {
    for name in BOTH {
        let fixture = fixture();
        let id = provider(name);
        let gone = choose(&fixture, &id, false).await;
        fixture.setup.set_problem(Some(missing(&id, &gone)));
        assert_eq!(fix_of(&fixture, &id).await, SetupFix::InstallCopy);
        fixture
            .planner
            .set_plan(sample_plan(id.clone(), "1.0.0", name));
        // The port stops reporting the old file once a working copy is chosen.
        fixture.setup.set_problem(None);

        fixture.service.install(&id).await.expect("install");
        let status = wait_until(&fixture, &id, |status| {
            status.state != ProviderSetupState::Installing
        })
        .await;

        let saved = fixture
            .settings
            .provider_binary(&id)
            .await
            .expect("read")
            .expect("chosen");
        assert!(
            saved.starts_with(&fixture.providers_root),
            "{name}: {saved:?}"
        );
        assert!(saved.is_file(), "{name}");
        assert_ne!(status.state, ProviderSetupState::Problem, "{name}");
        assert!(!gone.exists());
    }
}
