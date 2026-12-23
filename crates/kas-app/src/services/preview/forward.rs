//! The allow-list for forwarding a device port to a client.

use super::service::PreviewService;
use crate::AppResult;
use crate::services::lock;

impl PreviewService {
    /// Whether `port` may be forwarded: some live agent of this daemon has an `Up` server on it
    /// that is not a database, and the port is neither privileged nor one of the daemon's own.
    ///
    /// The target of a forward is always `127.0.0.1`, whatever the server bound to. A port that
    /// the last scan does not list is looked for once more, so a server that just started is
    /// not refused.
    ///
    /// # Errors
    /// The OS refusing the socket listing on that rescan, or storage failures.
    pub async fn forwardable(&self, port: u16) -> AppResult<bool> {
        if self.exclusions.reserves(port) {
            return Ok(false);
        }
        if lock(&self.table).serves(port) {
            return Ok(true);
        }
        self.scan().await?;
        Ok(lock(&self.table).serves(port))
    }
}
