//! Mailbox `send` / `inbox` / `mark_read` with delivery policy and loop guard.

mod digest;
mod guard;
mod hold;
mod policy;
mod send;
mod service;

pub use digest::{MESSAGE_REPLY_CAP, subject_repeats_body};
pub use policy::DeliveryPolicy;
pub use send::MessageDraft;
pub use service::MailboxService;
