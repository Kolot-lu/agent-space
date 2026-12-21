//! Safe archive detection and unpacking.

#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "archive/corrupt.rs"]
mod corrupt;
#[path = "archive/escape.rs"]
mod escape;
#[path = "archive/happy.rs"]
mod happy;
#[path = "archive/limits.rs"]
mod limits;
#[path = "archive/links.rs"]
mod links;
#[path = "archive/support.rs"]
mod support;
