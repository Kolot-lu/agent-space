//! Integration tests for [`CommandService`] on fakes.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod budget;
mod governor;
mod guard;
mod kill;
mod kill_race;
mod lane;
mod lost;
mod misc;
mod notify;
mod output_bytes;
mod queue;
mod restart;
mod scope;
mod secrets;
mod support;
