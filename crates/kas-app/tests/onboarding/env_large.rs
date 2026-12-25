//! Large `.env` imports through the real approve path: every key stored, partial failures
//! reported on the item, Retry redoing only what failed, undo removing everything stored.

use super::support::{Fx, empty_findings, fixture, seed_findings};
use kas_domain::{
    ChangeAuthor, ChangeKind, ChangesetId, EnvFileFound, EnvSkipReason, ItemStatus, RepoId,
    SecretEnv,
};
use std::fmt::Write as _;

const KEYS: usize = 150;

/// Dotenv text with `KEYS` filled keys, comments, quoted values, `export` and empty values.
fn big_env(prefix: &str, skip: &[usize]) -> String {
    let mut text = String::from("# generated fixture\n\n");
    for n in 0..KEYS {
        if skip.contains(&n) {
            continue;
        }
        if n % 25 == 0 {
            let _ = writeln!(text, "# section {n}");
        }
        let line = match n % 5 {
            0 => format!("{prefix}_{n:03}=\"quoted placeholder {n}\"\n"),
            1 => format!("{prefix}_{n:03}='single placeholder {n}'\n"),
            2 => format!("export {prefix}_{n:03}=placeholder-{n} # trailing comment\n"),
            _ => format!("{prefix}_{n:03}=placeholder-{n}\n"),
        };
        text.push_str(&line);
    }
    let _ = write!(text, "{prefix}_EMPTY_A=\n{prefix}_EMPTY_B=\"\"\n");
    text.push_str("SHARED_TOKEN=placeholder-shared\n");
    text
}

fn found(path: &str, text: &str) -> EnvFileFound {
    let name = path.rsplit('/').next().unwrap_or(path);
    EnvFileFound::from_dotenv(path.into(), name, text)
}

/// Plants `.env` + `.env.test` in the main repo and `.env` in the second repo, sharing a key.
fn seed_large(fx: &Fx) {
    let main = big_env("BACKEND", &[]);
    let test = big_env("TESTING", &[]);
    let other = big_env("WEB", &[]);
    fx.env_files.put(&fx.path_a, ".env", &main, false);
    fx.env_files.put(&fx.path_a, ".env.test", &test, false);
    fx.env_files.put(&fx.path_b, ".env", &other, false);
    let mut first = empty_findings(&fx.path_a);
    first.env_files = vec![found(".env", &main), found(".env.test", &test)];
    let mut second = empty_findings(&fx.path_b);
    second.env_files = vec![found(".env", &other)];
    fx.detector.insert(fx.path_a.clone(), first);
    fx.detector.insert(fx.path_b.clone(), second);
}

async fn imports(fx: &Fx, id: ChangesetId) -> Vec<(u16, RepoId, String, usize)> {
    let sheet = fx.changesets.get(fx.project, id).await.expect("sheet");
    sheet
        .items()
        .iter()
        .filter_map(|item| match item.kind() {
            ChangeKind::ImportSecrets {
                repo,
                relative,
                items,
                ..
            } => Some((
                item.index(),
                *repo,
                relative.to_string_lossy().into_owned(),
                items.len(),
            )),
            _ => None,
        })
        .collect()
}

async fn stored(fx: &Fx, repo: RepoId, env: &str) -> usize {
    fx.secrets
        .list(
            fx.project,
            Some(repo),
            Some(SecretEnv::new(env).expect("env")),
        )
        .await
        .expect("list")
        .len()
}

async fn status_of(fx: &Fx, id: ChangesetId, index: u16) -> ItemStatus {
    let sheet = fx.changesets.get(fx.project, id).await.expect("sheet");
    sheet
        .items()
        .iter()
        .find(|item| item.index() == index)
        .expect("item")
        .status()
        .clone()
}

#[tokio::test]
async fn large_env_files_import_every_key_and_empty_values_are_listed_as_skipped() {
    let fx = fixture().await;
    seed_large(&fx);
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::System)
        .await
        .expect("onboard");
    let offered = imports(&fx, run.id).await;
    assert_eq!(offered.len(), 3);
    assert!(offered.iter().all(|(_, _, _, keys)| *keys == KEYS + 1));
    let file = &run.findings[0].1.env_files[0];
    assert_eq!(file.empty_keys, ["BACKEND_EMPTY_A", "BACKEND_EMPTY_B"]);
    let note = fx.notes.recorded().last().cloned().expect("note").1;
    assert!(note.contains("2 keys with empty values skipped (BACKEND_EMPTY_A, BACKEND_EMPTY_B)"));
    fx.changesets
        .approve(fx.project, run.id, None)
        .await
        .expect("approve");
    for (index, _, _, _) in &offered {
        assert_eq!(status_of(&fx, run.id, *index).await, ItemStatus::Applied);
    }
    let repo_a = offered[0].1;
    let repo_b = offered[2].1;
    assert_eq!(stored(&fx, repo_a, "default").await, KEYS + 1);
    assert_eq!(stored(&fx, repo_a, "test").await, KEYS + 1);
    assert_eq!(stored(&fx, repo_b, "default").await, KEYS + 1);
}

#[tokio::test]
async fn a_file_with_only_empty_values_is_not_offered() {
    let fx = fixture().await;
    let text = "EMPTY_ONE=\nEMPTY_TWO=''\n";
    fx.env_files.put(&fx.path_a, ".env", text, false);
    let mut first = empty_findings(&fx.path_a);
    first.env_files = vec![found(".env", text)];
    seed_findings(&fx, first);
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::System)
        .await
        .expect("onboard");
    let file = &run.findings[0].1.env_files[0];
    assert_eq!(file.skip_reason, Some(EnvSkipReason::EmptyValues));
    assert_eq!(imports(&fx, run.id).await, []);
}

#[tokio::test]
async fn partial_failures_are_reported_retry_redoes_only_them_and_undo_removes_all() {
    let fx = fixture().await;
    seed_large(&fx);
    let run = fx
        .service
        .onboard(fx.project, ChangeAuthor::System)
        .await
        .expect("onboard");
    let (index, repo, _, _) = imports(&fx, run.id).await[0].clone();
    // The file changes after the offer: three keys lose their value.
    let gone = [3, 70, 140];
    fx.env_files
        .put(&fx.path_a, ".env", &big_env("BACKEND", &gone), false);
    fx.changesets
        .approve(fx.project, run.id, Some(index))
        .await
        .expect("approve");
    let ItemStatus::Failed { error } = status_of(&fx, run.id, index).await else {
        panic!("expected a failed item");
    };
    assert!(
        error.starts_with("imported 148 of 151; 3 failed: BACKEND_003 ("),
        "{error}"
    );
    assert!(error.contains("BACKEND_070") && error.contains("BACKEND_140"));
    assert!(!error.contains("placeholder"));
    assert_eq!(stored(&fx, repo, "default").await, KEYS - 2);
    fx.env_files
        .put(&fx.path_a, ".env", &big_env("BACKEND", &[]), false);
    fx.changesets
        .retry(fx.project, run.id, index)
        .await
        .expect("retry");
    assert_eq!(status_of(&fx, run.id, index).await, ItemStatus::Applied);
    assert_eq!(stored(&fx, repo, "default").await, KEYS + 1);
    fx.changesets
        .undo(fx.project, run.id, Some(index))
        .await
        .expect("undo");
    assert_eq!(stored(&fx, repo, "default").await, 0);
}
