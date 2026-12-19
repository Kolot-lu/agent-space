//! Chat attachment upload, lookup and path fallback formatting.

mod fallback;
mod mime;
mod service;

pub(crate) use fallback::append_path_fallback;
pub(crate) use service::load_in_project;
pub use service::{ATTACHMENT_MAX_BYTES, AttachmentService};
