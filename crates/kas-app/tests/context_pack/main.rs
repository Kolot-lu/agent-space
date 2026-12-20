//! Context pack assembly on memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod budget;
mod deliver;
mod messages;
mod plan;
mod records;
#[path = "../support/same_missing.rs"]
mod same_missing;
mod scope;
mod sections;
mod support;
