//! Behaviour suite for [`SecretRepo`].

use crate::ports::{ProjectRepo, SecretRepo};
use crate::testing::suites::helpers::{save_suite_project, unwrap_ok};
use kas_domain::{ProjectId, Secret, SecretEnv, SecretId, SecretName, SecretScope};
use time::OffsetDateTime;
use uuid::Uuid;

/// Runs the generic secret-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn SecretRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(41));
    let other = ProjectId::from_uuid(Uuid::from_u128(42));
    save_suite_project(projects, project, "SecAlpha", "secret-suite-a").await;
    save_suite_project(projects, other, "SecBeta", "secret-suite-b").await;

    let missing = SecretId::from_uuid(Uuid::from_u128(90));
    assert_eq!(unwrap_ok(repo.get(missing).await).flatten(), None);
    assert_eq!(
        unwrap_ok(repo.list_by_project(project).await)
            .unwrap_or_default()
            .len(),
        0
    );

    let (Some(alpha), Some(beta), Some(foreign)) = (
        must_secret(1, project, "ALPHA", "default"),
        must_secret(2, project, "BETA", "test"),
        must_secret(3, other, "ALPHA", "default"),
    ) else {
        return;
    };
    for row in [&alpha, &beta, &foreign] {
        assert!(repo.save(row).await.is_ok());
    }

    let loaded = unwrap_ok(repo.get(alpha.id()).await).flatten();
    assert_eq!(
        loaded.as_ref().map(|secret| secret.name().as_str()),
        Some("ALPHA")
    );
    let listed = unwrap_ok(repo.list_by_project(project).await).unwrap_or_default();
    assert_eq!(
        listed
            .iter()
            .map(|secret| secret.name().as_str())
            .collect::<Vec<_>>(),
        vec!["ALPHA", "BETA"]
    );

    let mut renamed = alpha.clone();
    assert!(
        renamed
            .set_description("updated".into(), OffsetDateTime::UNIX_EPOCH)
            .is_ok()
    );
    assert!(repo.save(&renamed).await.is_ok());
    let after = unwrap_ok(repo.get(alpha.id()).await).flatten();
    assert_eq!(after.as_ref().map(Secret::description), Some("updated"));

    assert!(repo.delete(alpha.id()).await.is_ok());
    assert_eq!(unwrap_ok(repo.get(alpha.id()).await).flatten(), None);
    assert!(repo.delete(alpha.id()).await.is_ok());
}

fn must_secret(n: u128, project: ProjectId, name: &str, env: &str) -> Option<Secret> {
    let name = unwrap_ok(SecretName::new(name))?;
    let env = unwrap_ok(SecretEnv::new(env))?;
    unwrap_ok(Secret::new(
        SecretId::from_uuid(Uuid::from_u128(n)),
        project,
        name,
        String::new(),
        SecretScope::Project,
        env,
        OffsetDateTime::UNIX_EPOCH,
    ))
}
