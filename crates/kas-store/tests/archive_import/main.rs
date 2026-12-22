//! Archive import on a real SQLite store: modes, references, rollback, files.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "../common/mod.rs"]
mod common;
mod dump;
mod harness;
mod modes;
mod placeholders;
mod rollback;
mod roundtrip;
mod seed;
#[allow(dead_code)]
#[path = "../archive_export/support.rs"]
mod support;
