//! Shared assertion: a foreign id must look exactly like a missing id.

#![allow(dead_code)]

use kas_app::testing::{monogram_new_project, write_bare_git_dir};
use kas_app::{AppError, Deps, ProjectService};
use kas_domain::Project;
use std::fmt::Display;

pub(crate) fn assert_same_missing(
    foreign: &AppError,
    missing: &AppError,
    foreign_id: &str,
    missing_id: &str,
) {
    assert!(matches!(foreign, AppError::NotFound { .. }), "{foreign:?}");
    assert_eq!(
        foreign.to_string().replace(foreign_id, "id"),
        missing.to_string().replace(missing_id, "id"),
    );
}

pub(crate) fn hide_pair(
    foreign: &AppError,
    missing: &AppError,
    foreign_id: impl Display,
    missing_id: impl Display,
) {
    assert_same_missing(
        foreign,
        missing,
        &foreign_id.to_string(),
        &missing_id.to_string(),
    );
}

pub(crate) async fn other_project(deps: &Deps, name: &str) -> (tempfile::TempDir, Project) {
    let git = tempfile::tempdir().expect("git");
    write_bare_git_dir(git.path(), "main");
    let project = ProjectService::new(deps.clone())
        .create(monogram_new_project(name, git.path().to_path_buf()))
        .await
        .expect("other");
    (git, project)
}
