//! Applying `SetRepoRoles`, `SetRepoAccess` and `SetPrimaryRepo`, and failing a stale `from`.

use super::support::{agent_author, fixture, propose};
use kas_domain::{ChangeAuthor, ChangeClass, ChangeKind, ItemStatus, RepoAccess, RoleName};

fn core() -> RoleName {
    RoleName::new("core").expect("role")
}

fn roles_kind(repo: kas_domain::RepoId, roles: Vec<RoleName>) -> ChangeKind {
    ChangeKind::SetRepoRoles {
        repo,
        name: String::new(),
        from: Vec::new(),
        roles,
    }
}

async fn stored_roles(fx: &super::support::Fx) -> Vec<RoleName> {
    fx.deps
        .projects
        .get(fx.project)
        .await
        .expect("get")
        .expect("project")
        .repos()
        .iter()
        .find(|repo| repo.id() == fx.repo)
        .expect("repo")
        .roles()
        .to_vec()
}

#[tokio::test]
async fn user_apply_updates_repo_roles_and_primary() {
    let fx = fixture().await;
    let sheet = propose(
        &fx,
        ChangeAuthor::User,
        "assign core",
        vec![roles_kind(fx.repo, vec![core()])],
    )
    .await;
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));
    assert_eq!(sheet.items()[0].class(), ChangeClass::Sensitive);
    assert_eq!(stored_roles(&fx).await, vec![core()]);
    let primary = propose(
        &fx,
        ChangeAuthor::User,
        "keep primary",
        vec![ChangeKind::SetPrimaryRepo {
            repo: fx.repo,
            name: String::new(),
            from: None,
        }],
    )
    .await;
    assert!(matches!(primary.items()[0].status(), ItemStatus::Applied));
    assert_eq!(primary.items()[0].class(), ChangeClass::Sensitive);
}

#[tokio::test]
async fn narrowing_repo_roles_is_safe_and_stale_from_fails() {
    let fx = fixture().await;
    kas_app::ProjectService::new(fx.deps.clone())
        .set_repo_roles(
            fx.project,
            fx.repo,
            vec![core(), RoleName::new("ui").unwrap()],
        )
        .await
        .expect("seed roles");
    let sheet = propose(
        &fx,
        agent_author(&fx),
        "narrow roles",
        vec![roles_kind(fx.repo, vec![core()])],
    )
    .await;
    assert_eq!(sheet.items()[0].class(), ChangeClass::Safe);
    assert!(matches!(sheet.items()[0].status(), ItemStatus::Applied));
    let pending = propose(
        &fx,
        agent_author(&fx),
        "expand roles",
        vec![roles_kind(
            fx.repo,
            vec![core(), RoleName::new("docs").unwrap()],
        )],
    )
    .await;
    assert_eq!(pending.items()[0].class(), ChangeClass::Sensitive);
    assert!(matches!(pending.items()[0].status(), ItemStatus::Pending));
    kas_app::ProjectService::new(fx.deps.clone())
        .set_repo_roles(fx.project, fx.repo, vec![RoleName::new("ui").unwrap()])
        .await
        .expect("mutate");
    let decided = fx
        .service
        .approve(fx.project, pending.id(), None)
        .await
        .expect("approve");
    match decided.items()[0].status() {
        ItemStatus::Failed { error } => assert!(error.contains("from"), "{error}"),
        other => panic!("expected Failed, got {other:?}"),
    }
}

fn access_kind(repo: kas_domain::RepoId, access: RepoAccess) -> ChangeKind {
    ChangeKind::SetRepoAccess {
        repo,
        name: String::new(),
        role: core(),
        from: RepoAccess::None,
        access,
        reset: false,
    }
}

#[tokio::test]
async fn resetting_repo_access_brings_back_the_default() {
    for chosen in [RepoAccess::Write, RepoAccess::Read, RepoAccess::None] {
        let fx = fixture().await;
        let projects = kas_app::ProjectService::new(fx.deps.clone());
        projects
            .set_repo_access(fx.project, fx.repo, &core(), chosen)
            .await
            .expect("choose");
        let reset = ChangeKind::SetRepoAccess {
            repo: fx.repo,
            name: String::new(),
            role: core(),
            from: RepoAccess::None,
            access: RepoAccess::None,
            reset: true,
        };
        let mut set = propose(&fx, ChangeAuthor::User, "reset", vec![reset]).await;
        if matches!(set.items()[0].status(), ItemStatus::Pending) {
            set = fx
                .service
                .approve(fx.project, set.id(), None)
                .await
                .expect("approve");
        }
        assert!(
            matches!(set.items()[0].status(), ItemStatus::Applied),
            "{chosen:?}: {:?}",
            set.items()[0].status()
        );
        let project = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
        let repo = &project.repos()[0];
        assert_eq!(repo.chosen_access(&core()), None, "{chosen:?}");
        // The only repo is primary and the role writes nowhere else.
        assert_eq!(project.access_for(repo, &core()), RepoAccess::Write);
    }
}

#[tokio::test]
async fn repo_access_moves_role_between_write_read_and_none() {
    let fx = fixture().await;
    let write = propose(
        &fx,
        ChangeAuthor::User,
        "write",
        vec![access_kind(fx.repo, RepoAccess::Write)],
    )
    .await;
    assert!(matches!(write.items()[0].status(), ItemStatus::Applied));
    assert_eq!(stored_roles(&fx).await, vec![core()]);
    let read = propose(
        &fx,
        agent_author(&fx),
        "narrow to read",
        vec![access_kind(fx.repo, RepoAccess::Read)],
    )
    .await;
    assert_eq!(read.items()[0].class(), ChangeClass::Safe);
    assert!(matches!(read.items()[0].status(), ItemStatus::Applied));
    assert_eq!(stored_roles(&fx).await, Vec::<RoleName>::new());
    let widen = propose(
        &fx,
        agent_author(&fx),
        "widen to write",
        vec![access_kind(fx.repo, RepoAccess::Write)],
    )
    .await;
    assert_eq!(widen.items()[0].class(), ChangeClass::Sensitive);
    assert!(matches!(widen.items()[0].status(), ItemStatus::Pending));
    kas_app::ProjectService::new(fx.deps.clone())
        .set_repo_access(fx.project, fx.repo, &core(), RepoAccess::None)
        .await
        .expect("mutate");
    let decided = fx
        .service
        .approve(fx.project, widen.id(), None)
        .await
        .expect("approve");
    assert!(matches!(
        decided.items()[0].status(),
        ItemStatus::Failed { .. }
    ));
}
