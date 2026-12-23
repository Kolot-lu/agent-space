//! Sidecar tests against a scripted daemon.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod access;
mod fake_daemon;
mod forward;
mod iroh;
mod pairing_proxy;
mod status;
