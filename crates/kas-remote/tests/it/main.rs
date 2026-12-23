//! Sidecar tests against a scripted daemon.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod access;
mod fake_daemon;
mod forward;
mod iroh;
mod maintenance;
mod maintenance_fake;
mod pairing_proxy;
mod preview_fake;
mod ssh_forward;
mod status;
