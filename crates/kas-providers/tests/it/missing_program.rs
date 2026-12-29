//! A chosen program that is gone or does not start is a problem whose fix replaces the program,
//! for every provider alike.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::common::spawner;
use kas_app::testing::FakeSettingsRepo;
use kas_app::{ProviderSetup, ProviderSetupStatus, SettingsRepo, SetupFix};
use kas_domain::ProviderId;
use kas_providers::{ProfileProviderSetup, SearchRoots};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const PROVIDERS: [(&str, &str); 2] = [("claude", "Claude Code"), ("cursor", "Cursor Agent")];

async fn status_of(id: &str, chosen: &Path, root: &Path) -> ProviderSetupStatus {
    let id = ProviderId::new(id).expect("id");
    let settings = Arc::new(FakeSettingsRepo::new());
    settings
        .save_provider_binary(&id, chosen)
        .await
        .expect("choose");
    ProfileProviderSetup::new(
        Arc::clone(&settings) as Arc<dyn SettingsRepo>,
        SearchRoots::new(root.to_path_buf(), Vec::new()),
        spawner(),
    )
    .status(&id)
    .await
    .expect("status")
}

#[tokio::test]
async fn a_chosen_program_that_is_gone_is_a_problem_to_replace() {
    for (id, name) in PROVIDERS {
        let dir = tempfile::tempdir().expect("tempdir");
        let gone: PathBuf = dir.path().join(id).join("bin");

        let problem = status_of(id, &gone, dir.path())
            .await
            .problem
            .expect("problem");

        assert_eq!(problem.fix, SetupFix::Reinstall, "{id}");
        assert!(problem.message.contains(name), "{}", problem.message);
        assert!(problem.message.contains(&gone.display().to_string()));
    }
}

#[cfg(unix)]
mod broken {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn program(dir: &Path, body: &str, mode: u32) -> PathBuf {
        let path = dir.join("program");
        std::fs::write(&path, body).expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("chmod");
        path
    }

    #[tokio::test]
    async fn a_program_that_fails_to_start_is_a_problem_to_replace() {
        let bodies = [
            // Exits with a failure and says nothing.
            ("#!/bin/sh\nexit 1\n", 0o755),
            // Its interpreter is gone.
            ("#!/nonexistent/interpreter\n", 0o755),
            // Not allowed to run.
            ("#!/bin/sh\necho 1.0.0\n", 0o644),
        ];
        for (id, name) in PROVIDERS {
            for (body, mode) in bodies {
                let dir = tempfile::tempdir().expect("tempdir");
                let path = program(dir.path(), body, mode);

                let problem = status_of(id, &path, dir.path())
                    .await
                    .problem
                    .expect("problem");

                assert_eq!(problem.fix, SetupFix::Reinstall, "{id}: {body:?}");
                assert!(problem.message.contains(name), "{}", problem.message);
                assert!(problem.message.contains("does not start"));
            }
        }
    }

    #[tokio::test]
    async fn a_program_that_starts_but_answers_oddly_is_not_called_broken() {
        for (id, _) in PROVIDERS {
            let dir = tempfile::tempdir().expect("tempdir");
            let path = program(dir.path(), "#!/bin/sh\necho 1.0.0\n", 0o755);

            let status = status_of(id, &path, dir.path()).await;

            assert_eq!(status.version.as_deref(), Some("1.0.0"), "{id}");
            let fix = status.problem.map(|problem| problem.fix);
            assert_ne!(fix, Some(SetupFix::Reinstall), "{id}");
        }
    }
}
