//! [`LimitService`] tests on in-memory fakes with a fixed clock.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

#[path = "limit_service/hit.rs"]
mod hit;
#[path = "limit_service/kind.rs"]
mod kind;
#[path = "limit_service/notes.rs"]
mod notes;
#[path = "limit_service/resume.rs"]
mod resume;
#[path = "limit_service/scope.rs"]
mod scope;
#[path = "limit_service/support.rs"]
mod support;
#[path = "limit_service/tick.rs"]
mod tick;
