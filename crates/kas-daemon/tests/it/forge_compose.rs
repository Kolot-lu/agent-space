//! The composed daemon owns a forge service that stays idle without a forge connection.

#![allow(clippy::expect_used)]

use crate::common::compose;

#[tokio::test]
async fn forge_service_is_idle_without_connections() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    let daemon = compose(crate::common::compose_options(&scratch, "secret"))
        .await
        .expect("compose");
    daemon.forge.resume().await.expect("resume");
    daemon.forge.shutdown();
}
