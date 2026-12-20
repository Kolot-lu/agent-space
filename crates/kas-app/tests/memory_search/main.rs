//! Memory service: search, records, read views and status.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod plan;
mod records;
#[path = "../support/same_missing.rs"]
mod same_missing;
mod search;
mod status;
mod support;
mod ui;
mod views;
