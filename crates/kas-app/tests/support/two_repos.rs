//! Rename the primary repo to `backend` and attach a `frontend` sibling.

use kas_domain::test_support::abs_path;
use kas_domain::{ProjectId, Repo, RepoId, RepoName};

/// Returns `(backend_id, frontend_id)` after saving the updated project.
pub(crate) async fn attach_backend_and_frontend(
    deps: &kas_app::Deps,
    project_id: ProjectId,
    front_folder: &str,
    front_branch: &str,
) -> (RepoId, RepoId) {
    let mut project = deps
        .projects
        .get(project_id)
        .await
        .expect("project")
        .expect("missing");
    let root = project.repos()[0].clone();
    let mut backend = Repo::new(
        root.id(),
        project.id(),
        RepoName::new("backend").expect("name"),
        root.path().to_path_buf(),
        root.default_branch().to_owned(),
        root.remote().map(str::to_owned),
        root.roles().to_vec(),
    )
    .expect("backend");
    backend.set_primary(true);
    let front_id = RepoId::from_uuid(deps.ids.next_uuid());
    let front = Repo::new(
        front_id,
        project.id(),
        RepoName::new("frontend").expect("name"),
        abs_path(front_folder),
        front_branch.to_owned(),
        None,
        Vec::new(),
    )
    .expect("frontend");
    project.set_repos(vec![backend, front]).expect("repos");
    deps.projects.save(&project).await.expect("save");
    (root.id(), front_id)
}
