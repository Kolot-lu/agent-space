//! OS-notification source: turns "needs you" and end-of-work events into short notices.

mod channel;
mod notice;
mod prefs;
mod service;
mod source;
mod text;
mod throttle;

pub use channel::{EventChannel, NotifyChannel};
pub use notice::{Notice, NoticeKind};
pub use prefs::{EnabledKinds, MemoryNotifyPrefs, NotifyPrefsStore};
pub use service::NotifyService;
