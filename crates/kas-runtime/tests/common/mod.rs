//! Shared helpers for `kas-runtime` integration tests.
//!
//! Not every test binary uses every helper; that is expected for a shared support module.
#![allow(dead_code)]
#![allow(unused_imports)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod process;

pub(crate) use process::{assert_process_tree_gone, fixture_path, process_alive};
