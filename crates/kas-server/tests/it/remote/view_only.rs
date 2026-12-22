//! View-only sessions: every mutating command is refused.

use super::sample::sample;
use super::support::open_paired;
use kas_domain::DevicePermission as Domain;
use kas_protocol::{Command, CommandOutput, ErrorCode, Outcome, RequestId};
use kas_server::testing::{expect_success, send_request};

#[tokio::test]
async fn every_non_read_only_command_is_forbidden_for_a_view_only_device() {
    let (harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    let mut checked = 0u32;
    for (variant, read_only) in Command::CLASSES {
        if *read_only {
            continue;
        }
        checked += 1;
        let command = sample(variant);
        assert_eq!(command.name(), *variant);
        assert!(!command.is_read_only());
        send_request(&mut opened.ws, RequestId(checked), command).await;
        match expect_success(&mut opened.ws, RequestId(checked)).await {
            Outcome::Failure { error } => {
                assert_eq!(error.code, ErrorCode::Forbidden, "{variant}");
            }
            Outcome::Success { .. } => panic!("{variant} ran in a view-only session"),
        }
    }
    assert!(checked > 100, "table looks too small: {checked}");
    let rows = harness.remote.list_audit(1000, None).await.expect("audit");
    assert_eq!(rows.len(), checked as usize);
}

#[tokio::test]
async fn view_only_devices_can_still_read() {
    let (_harness, _keys, mut opened) = open_paired(Domain::ViewOnly).await;
    send_request(&mut opened.ws, RequestId(1), Command::ListProjects).await;
    assert!(matches!(
        expect_success(&mut opened.ws, RequestId(1)).await,
        Outcome::Success {
            output: CommandOutput::Projects { .. }
        }
    ));
}

#[tokio::test]
async fn permission_change_applies_to_a_live_session() {
    let (harness, keys, mut opened) = open_paired(Domain::Full).await;
    harness
        .remote
        .set_permission(&keys.public_key(), Domain::ViewOnly)
        .await
        .expect("downgrade");
    let command = sample("CreatePairingCode");
    send_request(&mut opened.ws, RequestId(1), command).await;
    match expect_success(&mut opened.ws, RequestId(1)).await {
        Outcome::Failure { error } => assert_eq!(error.code, ErrorCode::Forbidden),
        Outcome::Success { .. } => panic!("downgrade ignored"),
    }
}
