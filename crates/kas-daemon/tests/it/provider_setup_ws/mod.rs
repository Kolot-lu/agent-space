//! Provider setup commands over `/ui`, with the launch key recorded on a fake connector.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::too_many_lines
)]

mod install;
mod sign_in;
mod statuses;
mod support;
mod vault_prompt;
