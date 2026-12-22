//! Challenge, proof, authorize, revoke, audit and prune.

use crate::support::{client, fx, pair};
use kas_app::{AppEvent, DeviceCrypto, RemoteAudit, Unauthorized};
use kas_domain::{DevicePermission, client_message, server_message};
use std::time::Duration;

#[tokio::test]
async fn paired_client_passes_the_handshake() {
    let fx = fx();
    let (crypto, key) = client(1);
    pair(&fx, key, DevicePermission::ViewOnly)
        .await
        .expect("pair");
    let nonce_c = [5u8; 32];
    let challenge = fx.service.challenge(&key, &nonce_c);
    assert!(crypto.verify(
        &challenge.daemon_key,
        &server_message(&nonce_c, &key),
        &challenge.sig_s
    ));
    let sig = crypto.sign(&client_message(&challenge.nonce_s, &challenge.daemon_key));
    let session = fx
        .service
        .verify_proof(&key, &challenge.nonce_s, &sig)
        .await
        .expect("session");
    assert_eq!(session.permission, DevicePermission::ViewOnly);
    assert_eq!(session.name, "laptop");
    let listed = fx.service.list_clients().await.expect("list");
    assert!(listed[0].last_seen().is_some());
}

#[tokio::test]
async fn unknown_revoked_and_bad_proofs_look_the_same() {
    let fx = fx();
    let (crypto, key) = client(1);
    let (stranger, stranger_key) = client(2);
    pair(&fx, key, DevicePermission::Full).await.expect("pair");
    let challenge = fx.service.challenge(&key, &[1; 32]);
    let msg = client_message(&challenge.nonce_s, &challenge.daemon_key);
    let unknown = fx
        .service
        .verify_proof(&stranger_key, &challenge.nonce_s, &stranger.sign(&msg))
        .await;
    assert_eq!(unknown, Err(Unauthorized));
    let wrong_sig = fx
        .service
        .verify_proof(&key, &challenge.nonce_s, &stranger.sign(&msg))
        .await;
    assert_eq!(wrong_sig, Err(Unauthorized));
    fx.service.revoke(&key).await.expect("revoke");
    let revoked = fx
        .service
        .verify_proof(&key, &challenge.nonce_s, &crypto.sign(&msg))
        .await;
    assert_eq!(revoked, Err(Unauthorized));
    assert_eq!(fx.service.authorize(&key).await, Err(Unauthorized));
    assert!(
        fx.bus
            .published()
            .contains(&AppEvent::RemoteClientRevoked(key))
    );
}

#[tokio::test]
async fn proof_for_an_old_nonce_fails() {
    let fx = fx();
    let (crypto, key) = client(1);
    pair(&fx, key, DevicePermission::Full).await.expect("pair");
    let first = fx.service.challenge(&key, &[1; 32]);
    let second = fx.service.challenge(&key, &[2; 32]);
    assert_ne!(first.nonce_s, second.nonce_s);
    let old = crypto.sign(&client_message(&first.nonce_s, &first.daemon_key));
    let replay = fx.service.verify_proof(&key, &second.nonce_s, &old).await;
    assert_eq!(replay, Err(Unauthorized));
}

#[tokio::test]
async fn permission_change_is_visible_to_authorize() {
    let fx = fx();
    let (_, key) = client(1);
    pair(&fx, key, DevicePermission::Full).await.expect("pair");
    fx.service
        .set_permission(&key, DevicePermission::ViewOnly)
        .await
        .expect("set");
    assert_eq!(
        fx.service.authorize(&key).await,
        Ok(DevicePermission::ViewOnly)
    );
    let (_, missing) = client(7);
    assert!(fx.service.revoke(&missing).await.is_err());
}

#[tokio::test]
async fn audit_rows_are_written_and_pruned_after_ninety_days() {
    let fx = fx();
    let (_, key) = client(1);
    let row = |command| RemoteAudit {
        key,
        name: "laptop",
        command,
        ok: true,
    };
    fx.service.record(row("StopAgent")).await.expect("record");
    fx.clock.advance(Duration::from_hours(24 * 89));
    fx.service.record(row("PauseAgent")).await.expect("record");
    assert_eq!(fx.service.prune_audit().await.expect("prune"), 0);
    fx.clock.advance(Duration::from_hours(48));
    assert_eq!(fx.service.prune_audit().await.expect("prune"), 1);
    let left = fx.service.list_audit(10, None).await.expect("list");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].command, "PauseAgent");
}

#[tokio::test]
async fn fake_daemon_is_stable() {
    let fx = fx();
    assert_eq!(fx.daemon.public_key(), fx.service.daemon_key());
}
