//! Mailbox `send` / `inbox` / `mark_read` with delivery policy and loop guard.

mod digest;
mod policy;
mod send;
mod service;

pub use policy::DeliveryPolicy;
pub use send::MessageDraft;
pub use service::MailboxService;
