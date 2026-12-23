//! `/ui` file lookup for the composer `@` picker.

use super::*;
use kas_protocol::{Command, CommandOutput, ErrorCode, Outcome, RequestId};

#[tokio::test]
async fn list_repo_files_ranks_matches_and_honours_limit() {
    let (mut socket, ui) = connect_welcomed("secret").await;
    let git = make_git_dir();
    let project = create_project(
        &mut socket,
        "Repo files",
        git.path().to_string_lossy().into_owned(),
    )
    .await;
    ui.memory_fakes
        .files
        .set_tracked_paths(&["docs/readme.md", "src/main.rs", "src/lib.rs"])
        .expect("tracked");

    send_request(
        &mut socket,
        RequestId(40),
        Command::ListRepoFiles {
            project: project.clone(),
            query: Some("main".into()),
            limit: None,
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RepoFiles { paths },
    } = expect_success(&mut socket, RequestId(40)).await
    else {
        panic!("expected RepoFiles");
    };
    assert_eq!(paths, ["src/main.rs"]);

    send_request(
        &mut socket,
        RequestId(41),
        Command::ListRepoFiles {
            project,
            query: None,
            limit: Some(2),
        },
    )
    .await;
    let Outcome::Success {
        output: CommandOutput::RepoFiles { paths },
    } = expect_success(&mut socket, RequestId(41)).await
    else {
        panic!("expected RepoFiles");
    };
    assert_eq!(paths, ["docs/readme.md", "src/lib.rs"]);
}

#[tokio::test]
async fn list_repo_files_of_unknown_project_is_not_found() {
    let (mut socket, _ui) = connect_welcomed("secret").await;
    send_request(
        &mut socket,
        RequestId(42),
        Command::ListRepoFiles {
            project: kas_protocol::ProjectId::new("00000000-0000-0000-0000-000000000099"),
            query: None,
            limit: None,
        },
    )
    .await;
    let Outcome::Failure { error } = expect_success(&mut socket, RequestId(42)).await else {
        panic!("expected failure");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
}
