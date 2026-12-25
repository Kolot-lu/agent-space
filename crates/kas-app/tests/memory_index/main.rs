//! Memory service: incremental index refresh and the embedding queue.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod embed;
mod failures;
mod refresh;
mod rekey;
mod repos;
mod support;
