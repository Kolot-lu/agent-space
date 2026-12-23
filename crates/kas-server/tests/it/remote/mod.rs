//! Device handshake, pairing and view-only enforcement over a real socket.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod audit;
mod folders;
mod handshake;
mod maintenance;
mod sample;
mod support;
mod view_only;
