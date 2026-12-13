//! Behaviour suite for [`ProjectRepo`].

use crate::AppError;
use crate::ports::{Clock, IdGen, ProjectRepo};
use crate::testing::{FixedClock, SequentialIdGen};
use kas_domain::{Project, ProjectId, ProjectName};
use std::time::Duration;
use time::OffsetDateTime;

/// Runs the generic [`ProjectRepo`] checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails (the port violated the contract).
pub async fn run(repo: &dyn ProjectRepo) {
    let ids = SequentialIdGen::new();
    let clock = FixedClock::new(OffsetDateTime::UNIX_EPOCH);

    let missing = ProjectId::from_uuid(ids.next_uuid());
    let got = repo.get(missing).await;
    assert!(matches!(got, Ok(None)));

    let deleted = repo.delete(missing).await;
    assert!(matches!(
        deleted,
        Err(AppError::NotFound {
            entity: "project",
            ..
        })
    ));

    let name_a = ProjectName::new("Alpha");
    assert!(name_a.is_ok());
    let Ok(name_a) = name_a else {
        return;
    };
    let name_b = ProjectName::new("Beta");
    assert!(name_b.is_ok());
    let Ok(name_b) = name_b else {
        return;
    };

    let id_later = ProjectId::from_uuid(ids.next_uuid());
    let id_earlier = ProjectId::from_uuid(ids.next_uuid());

    clock.advance(Duration::from_secs(10));
    let later = Project::new(id_later, name_b.clone(), clock.now());
    clock.set(OffsetDateTime::UNIX_EPOCH);
    let earlier = Project::new(id_earlier, name_a, clock.now());

    assert!(repo.save(&later).await.is_ok());
    assert!(repo.save(&earlier).await.is_ok());

    let listed = repo.list().await;
    assert!(listed.is_ok());
    if let Ok(projects) = listed {
        assert_eq!(projects.len(), 2);
        assert_eq!(projects[0].id(), id_earlier);
        assert_eq!(projects[1].id(), id_later);
    }

    let mut renamed = earlier.clone();
    renamed.rename(name_b);
    assert!(repo.save(&renamed).await.is_ok());
    let round_trip = repo.get(id_earlier).await;
    assert!(matches!(round_trip, Ok(Some(ref project)) if project.name().as_str() == "Beta"));

    assert!(repo.delete(id_earlier).await.is_ok());
    assert!(matches!(repo.get(id_earlier).await, Ok(None)));
}
