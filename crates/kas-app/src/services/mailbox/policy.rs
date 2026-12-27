//! Configurable auto-delivery limits for [`super::MailboxService`].

/// Configurable auto-delivery limits for [`super::MailboxService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryPolicy {
    /// Deliveries of free mail between the same two agents, counted both ways over a rolling
    /// hour, that may pass with neither of them working. Then their mail is held in the inbox
    /// until one works or the window slides. Default is 10: five round trips settle a
    /// question, and a ping-pong loop passes that within minutes.
    pub max_exchanges_without_work: u32,
}

impl Default for DeliveryPolicy {
    fn default() -> Self {
        Self {
            max_exchanges_without_work: 10,
        }
    }
}
