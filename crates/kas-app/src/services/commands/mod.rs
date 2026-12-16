//! Command queue service (admission first; full service follows).

mod admission;

pub use admission::{CommandLimits, admit};
