//! Domain / app ↔ protocol DTO mapping (only place this conversion is allowed).

mod agent;
mod doctor;
mod error;
mod event;
mod ids;
mod message;
mod permission;
mod project;
mod task;
mod time;

pub(crate) use agent::{agent, permission_mode_in, spawn_fields};
pub(crate) use doctor::doctor_report;
pub(crate) use error::api_error;
pub(crate) use event::{agent_event, event};
pub(crate) use ids::{parse_agent_id, parse_permission_request_id, parse_project_id};
pub(crate) use message::message;
pub(crate) use permission::permission_request;
pub(crate) use project::project;
pub(crate) use task::task;
