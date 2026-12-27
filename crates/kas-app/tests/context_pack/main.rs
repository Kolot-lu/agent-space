//! Context pack assembly on memory fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod budget;
mod deliver;
mod messages;
mod plan;
mod records;
mod relevance;
#[path = "../support/same_missing.rs"]
mod same_missing;
mod scope;
mod secrets;
mod sections;
mod state_block;
mod support;
