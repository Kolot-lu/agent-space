//! `TemplateService`: starters, import, export, preview and apply on fakes.

#![allow(
    clippy::assert_is_empty,
    clippy::expect_used,
    clippy::panic,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::unwrap_used
)]

mod apply;
#[path = "../support/bundle_fx.rs"]
mod bundle_fx;
mod export;
mod gallery;
mod import;
mod preview;
mod support;
