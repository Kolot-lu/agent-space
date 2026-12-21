//! Chat attachment upload, lookup and path fallback formatting.

mod fallback;
mod mime;
mod service;
mod unpack;

pub(crate) use fallback::append_path_fallback;
pub use fallback::{append_prompt_fallback, format_human_size};
pub(crate) use service::load_attachment;
pub use service::{ATTACHMENT_MAX_BYTES, AttachmentService};
pub use unpack::UnpackedAttachment;
