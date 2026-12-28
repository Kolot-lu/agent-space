//! Where the proxy dials a device, and why it sometimes cannot.

use super::Registry;
use kas_protocol::{ApiError, DeviceStatus, ErrorCode};
use std::time::Duration;

fn refusal(code: ErrorCode, message: &str) -> ApiError {
    ApiError {
        code,
        message: message.to_owned(),
    }
}

impl Registry {
    /// The dial address of `device`, waiting up to `wait` for its transport.
    ///
    /// A link that ended with a terminal refusal never brings its transport back by itself, so
    /// the wait ends at once with `Unauthorized` instead of running out the clock.
    pub(crate) async fn dial_or_refuse(
        &self,
        device: &str,
        wait: Duration,
    ) -> Result<String, ApiError> {
        // Subscribing before the first check means a refusal cannot slip in between.
        let mut changes = self.ctx.board.subscribe();
        let endpoint = self.endpoint(device, wait);
        tokio::pin!(endpoint);
        loop {
            if matches!(self.ctx.board.get(device), Some(DeviceStatus::Unauthorized)) {
                return Err(refusal(
                    ErrorCode::Unauthorized,
                    "the device does not accept this computer",
                ));
            }
            tokio::select! {
                found = &mut endpoint => {
                    return found.map(|endpoint| endpoint.url).ok_or_else(|| {
                        refusal(
                            ErrorCode::ProviderUnavailable,
                            "the device is not reachable right now",
                        )
                    });
                }
                // A lagged receiver only means more changes; the status is read again above.
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) = changes.recv() => {}
            }
        }
    }
}
