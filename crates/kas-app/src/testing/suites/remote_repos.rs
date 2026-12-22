//! Behaviour suites for [`PairedClientRepo`] and [`RemoteAuditRepo`].

use crate::ports::{PairedClientRepo, RemoteAuditRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::{
    AuditOutcome, ClientKey, DevicePermission, PairedClient, RemoteAuditEntry, RestorePairedClient,
};
use time::{Duration, OffsetDateTime};

fn at() -> OffsetDateTime {
    OffsetDateTime::UNIX_EPOCH + Duration::days(20_000)
}

fn client(seed: u8, name: &str, permission: DevicePermission, at: OffsetDateTime) -> PairedClient {
    PairedClient::restore(RestorePairedClient {
        key: ClientKey::from_bytes([seed; 32]),
        name: name.to_owned(),
        permission,
        created_at: at,
        last_seen: None,
        revoked_at: None,
    })
}

/// Runs the generic paired-client checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run_clients(repo: &dyn PairedClientRepo) {
    let now = at();
    let first = ClientKey::from_bytes([1; 32]);
    assert_eq!(unwrap_ok(repo.get(&first).await).flatten(), None);
    let one = client(1, "laptop", DevicePermission::Full, now);
    let two = client(
        2,
        "phone",
        DevicePermission::ViewOnly,
        now + Duration::minutes(1),
    );
    unwrap_ok(repo.save(&two).await);
    unwrap_ok(repo.save(&one).await);
    let listed = unwrap_ok(repo.list().await).unwrap_or_default();
    assert_eq!(listed, vec![one.clone(), two]);
    let updated = one
        .with_permission(DevicePermission::ViewOnly)
        .seen(now + Duration::minutes(5))
        .revoked(now + Duration::minutes(6));
    unwrap_ok(repo.save(&updated).await);
    let loaded = unwrap_ok(repo.get(&first).await).flatten();
    assert_eq!(loaded.as_ref(), Some(&updated));
    assert!(updated.is_revoked());
    assert_eq!(unwrap_ok(repo.list().await).unwrap_or_default().len(), 2);
}

fn entry(seed: u8, command: &str, secs: i64, outcome: AuditOutcome) -> RemoteAuditEntry {
    RemoteAuditEntry {
        client_key: ClientKey::from_bytes([seed; 32]),
        client_name: "laptop".into(),
        command: command.into(),
        at: at() + Duration::seconds(secs),
        outcome,
    }
}

/// Runs the generic audit checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run_audit(repo: &dyn RemoteAuditRepo) {
    let first = ClientKey::from_bytes([1; 32]);
    assert_eq!(
        unwrap_ok(repo.list(10, None).await)
            .unwrap_or_default()
            .len(),
        0
    );
    unwrap_ok(
        repo.append(&entry(1, "StopAgent", 0, AuditOutcome::Ok))
            .await,
    );
    unwrap_ok(
        repo.append(&entry(2, "SpawnAgent", 1, AuditOutcome::Error))
            .await,
    );
    unwrap_ok(
        repo.append(&entry(1, "PauseAgent", 2, AuditOutcome::Ok))
            .await,
    );
    let all = unwrap_ok(repo.list(10, None).await).unwrap_or_default();
    let names: Vec<&str> = all.iter().map(|row| row.command.as_str()).collect();
    assert_eq!(names, ["PauseAgent", "SpawnAgent", "StopAgent"]);
    assert_eq!(
        unwrap_ok(repo.list(2, None).await)
            .unwrap_or_default()
            .len(),
        2
    );
    let mine = unwrap_ok(repo.list(10, Some(&first)).await).unwrap_or_default();
    assert_eq!(mine.len(), 2);
    assert!(mine.iter().all(|row| row.client_key == first));
    assert_eq!(all[1].outcome, AuditOutcome::Error);
    let removed = unwrap_ok(repo.prune_before(at() + Duration::seconds(2)).await);
    assert_eq!(removed, Some(2));
    assert_eq!(
        unwrap_ok(repo.list(10, None).await)
            .unwrap_or_default()
            .len(),
        1
    );
}
