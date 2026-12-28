//! `kas provider install claude` against a fake release; nothing is downloaded or started.

#![allow(clippy::expect_used)]

use kas_app::testing::{FakeArtifactFetcher, FakeInstallPlanner, sample_plan};
use kas_app::{CancelFlag, InstallPlan};
use kas_daemon::{ProviderInstallEnv, run_provider_install_io};
use kas_domain::ProviderId;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn adapter_plan() -> InstallPlan {
    let mut plan = sample_plan(
        ProviderId::new("claude").expect("provider"),
        "1.2.3",
        "claude-agent-acp",
    );
    plan.artifacts[0].size = Some(230_400_000);
    plan
}

struct Ran {
    code: u8,
    out: String,
    err: String,
}

async fn install(data_dir: &Path, cli: Option<PathBuf>, planner: FakeInstallPlanner) -> Ran {
    let env = ProviderInstallEnv {
        provider: "claude".to_owned(),
        data_dir: data_dir.to_path_buf(),
        cli,
        users_adapter: None,
        planner: Arc::new(planner),
        fetcher: Arc::new(FakeArtifactFetcher::new()),
        cancel: CancelFlag::new(),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_provider_install_io(env, &mut out, &mut err).await;
    Ran {
        code,
        out: String::from_utf8(out).expect("utf8"),
        err: String::from_utf8(err).expect("utf8"),
    }
}

fn release() -> FakeInstallPlanner {
    let planner = FakeInstallPlanner::new();
    planner.set_adapter_plan(adapter_plan());
    planner
}

#[tokio::test]
async fn downloads_the_adapter_once_and_says_the_size_first() {
    let data = tempfile::tempdir().expect("temp");
    let cli = Some(PathBuf::from("claude"));

    let first = install(data.path(), cli.clone(), release()).await;
    let second = install(data.path(), cli, release()).await;

    assert_eq!((first.code, second.code), (0, 0), "{}", first.err);
    assert!(first.out.contains("(231 MB)"), "{}", first.out);
    assert!(
        data.path()
            .join("providers/claude-acp/1.2.3/claude-agent-acp")
            .is_file()
    );
    assert!(second.out.contains("already installed"), "{}", second.out);
    assert!(!second.out.contains("Downloading"), "{}", second.out);
}

#[tokio::test]
async fn refuses_without_claude_code() {
    let data = tempfile::tempdir().expect("temp");

    let ran = install(data.path(), None, release()).await;

    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("not installed"), "{}", ran.err);
    assert!(!data.path().join("providers").exists());
}

#[tokio::test]
async fn fails_when_the_release_cannot_be_read() {
    let data = tempfile::tempdir().expect("temp");

    let ran = install(
        data.path(),
        Some(PathBuf::from("claude")),
        FakeInstallPlanner::new(),
    )
    .await;

    assert_eq!(ran.code, 2);
    assert!(ran.err.contains("adapter release"), "{}", ran.err);
}
