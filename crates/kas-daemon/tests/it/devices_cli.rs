//! `kas devices` against a real composed daemon: pair, list, revoke, and the computer is out.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use crate::remote_sidecar::{Daemon, pair, start_daemon_with};
use kas_daemon::{DevicesAction, DevicesCliArgs, run_devices_io};
use kas_protocol::{DevicePermission, DeviceStatus};
use kas_remote::testing::{Rig, recv_text};
use std::time::Duration;

async fn devices(daemon: &Daemon, action: DevicesAction) -> (u8, String, String) {
    let args = DevicesCliArgs {
        bind: daemon.addr,
        token: None,
        data_dir: Some(daemon.data.path().to_path_buf()),
        action,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_devices_io(args, &mut out, &mut err).await;
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[tokio::test]
async fn a_revoked_computer_loses_its_open_connection_and_stays_out() {
    let (daemon, _) = start_daemon_with(None).await;
    std::fs::write(daemon.data.path().join("ui.token"), "ui-token").expect("token file");
    let (code, out, err) = devices(&daemon, DevicesAction::List).await;
    assert_eq!((code, out.trim()), (0, "No paired computers."), "{err}");

    let rig = Rig::start().await;
    let (mut control, device) = pair(&daemon, &rig, DevicePermission::Full).await;
    let (mut app, _welcome) = rig.proxy(&device, &rig.token).await;

    let (code, listed, err) = devices(&daemon, DevicesAction::List).await;
    assert_eq!(code, 0, "{err}");
    let row: Vec<&str> = listed
        .lines()
        .nth(1)
        .expect("one computer")
        .split("  ")
        .collect();
    let row: Vec<&str> = row
        .iter()
        .map(|c| c.trim())
        .filter(|c| !c.is_empty())
        .collect();
    let (name, key) = (row[0].to_owned(), row[3].to_owned());
    assert_eq!(&row[1..3], ["full", "active"], "{listed}");

    let (code, out, err) = devices(&daemon, DevicesAction::Revoke("nobody".into())).await;
    assert_eq!(code, 1, "{out}");
    assert!(err.contains(&key) && err.contains(&name), "{err}");
    let (_, listed, _) = devices(&daemon, DevicesAction::List).await;
    assert!(listed.contains("active"), "{listed}");

    let (code, out, err) = devices(&daemon, DevicesAction::Revoke(name)).await;
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("Revoked "), "{out}");

    let closed = async { while recv_text(&mut app).await.is_some() {} };
    tokio::time::timeout(Duration::from_secs(20), closed)
        .await
        .expect("the open connection ends");
    control
        .status_where(&device, |status| {
            matches!(status, DeviceStatus::Offline { .. }).then_some(())
        })
        .await;

    let (_, listed, _) = devices(&daemon, DevicesAction::List).await;
    assert!(listed.contains("revoked"), "{listed}");
    let (code, out, _) = devices(&daemon, DevicesAction::Revoke(key)).await;
    assert_eq!(code, 0);
    assert!(out.contains("already revoked"), "{out}");
    rig.stop().await;
}
