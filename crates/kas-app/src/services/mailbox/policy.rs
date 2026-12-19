//! Configurable auto-delivery limits for [`super::MailboxService`].

/// Configurable auto-delivery limits for [`super::MailboxService`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryPolicy {
    /// Maximum successful auto-deliveries per agent in a rolling one-hour window.
    ///
    /// When the count for an agent reaches this limit, further auto-deliveries are held in the
    /// inbox until the window slides (loop guard). Default is 10.
    pub max_auto_deliveries_per_hour: u32,
}

impl Default for DeliveryPolicy {
    fn default() -> Self {
        Self {
            max_auto_deliveries_per_hour: 10,
        }
    }
}
