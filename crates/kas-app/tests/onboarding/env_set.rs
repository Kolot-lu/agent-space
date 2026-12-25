//! The `.env`, `.env.local`, `.env.test`, `.env.example` set: every real file is offered.

use super::support::{Fx, empty_findings, env_file, fixture, seed_findings};
use kas_domain::{ChangeAuthor, ChangeKind, ChangesetId, EnvSkipReason, ItemStatus};

fn seed_four(fx: &Fx) {
    let mut first = empty_findings(&fx.path_a);
    first.env_files = vec![
        env_file(".env", "default", false, &["DEFAULT_KEY", "SHARED_KEY"]),
        env_file(
            ".env.example",
            "default",
            true,
            &["DEFAULT_KEY", "SHARED_KEY"],
        ),
        env_file(".env.local", "local", false, &["LOCAL_KEY", "SHARED_KEY"]),
        env_file(".env.test", "test", false, &["SHARED_KEY", "TEST_KEY"]),
    ];
    seed_findings(fx, first);
}

async fn pending_imports(fx: &Fx, id: ChangesetId) -> Vec<(String, String, usize)> {
    let sheet = fx.changesets.get(fx.project, id).await.expect("sheet");
    sheet
        .items()
        .iter()
        .filter(|item| matches!(item.status(), ItemStatus::Pending))
        .filter_map(|item| match item.kind() {
            ChangeKind::ImportSecrets {
                relative,
                env,
                items,
                ..
            } => Some((
                relative.to_string_lossy().into_owned(),
                env.as_str().to_owned(),
                items.len(),
            )),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn three_real_env_files_are_offered_on_every_run_and_the_example_is_skipped() {
    let fx = fixture().await;
    seed_four(&fx);
    let expected = [
        (".env".to_owned(), "default".to_owned(), 2),
        (".env.local".to_owned(), "local".to_owned(), 2),
        (".env.test".to_owned(), "test".to_owned(), 2),
    ];
    for author in [ChangeAuthor::System, ChangeAuthor::User] {
        let run = fx
            .service
            .onboard(fx.project, author)
            .await
            .expect("onboard");
        assert_eq!(pending_imports(&fx, run.id).await, expected);
        let reasons: Vec<_> = run.findings[0]
            .1
            .env_files
            .iter()
            .map(|file| (file.offered, file.skip_reason))
            .collect();
        assert_eq!(
            reasons,
            [
                (true, None),
                (false, Some(EnvSkipReason::Example)),
                (true, None),
                (true, None),
            ]
        );
    }
}
