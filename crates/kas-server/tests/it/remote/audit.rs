//! Audit rows for mutating device commands.

use super::support::open_paired;
use kas_domain::{AuditOutcome, DevicePermission as Domain};
use kas_protocol::{Command, CommandOutput, DevicePermission, Outcome, RequestId};
use kas_server::testing::{expect_success, send_request};

#[tokio::test]
async fn mutating_commands_are_audited_and_reads_are_not() {
    let (harness, keys, mut opened) = open_paired(Domain::Full).await;
    send_request(&mut opened.ws, RequestId(1), Command::ListProjects).await;
    expect_success(&mut opened.ws, RequestId(1)).await;
    send_request(
        &mut opened.ws,
        RequestId(2),
        Command::CreatePairingCode {
            permission: DevicePermission::ViewOnly,
            name: None,
        },
    )
    .await;
    assert!(matches!(
        expect_success(&mut opened.ws, RequestId(2)).await,
        Outcome::Success {
            output: CommandOutput::PairingCode { .. }
        }
    ));
    let rows = harness.remote.list_audit(10, None).await.expect("audit");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].command, "CreatePairingCode");
    assert_eq!(rows[0].outcome, AuditOutcome::Ok);
    assert_eq!(rows[0].client_key, keys.public_key());
}
