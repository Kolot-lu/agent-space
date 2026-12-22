//! A local relay and endpoint settings that need no internet, for iroh tests.

use super::Rig;
use crate::{DirectOpener, IrohOpener, IrohSettings, TransportOpener};
use iroh::endpoint::Builder;
use iroh::test_utils::run_relay_server;
use iroh::tls::CaTlsConfig;
use iroh::{RelayMap, RelayMode};
use std::path::Path;
use std::sync::Arc;

/// A relay on the loopback interface; it stops when dropped.
pub struct IrohLab {
    map: RelayMap,
    url: String,
    _server: Box<dyn std::any::Any + Send + Sync>,
}

fn iroh_opener(dir: &Path, client: &IrohSettings) -> Arc<dyn TransportOpener> {
    let opener = IrohOpener::for_data_dir(dir, Arc::new(DirectOpener)).expect("opener");
    Arc::new(opener.with_settings(client))
}

fn trust_local(builder: Builder) -> Builder {
    builder.ca_tls_config(CaTlsConfig::insecure_skip_verify())
}

impl IrohLab {
    /// Starts the relay.
    ///
    /// # Panics
    /// When the relay cannot start.
    pub async fn start() -> Self {
        let (map, url, server) = run_relay_server().await.expect("relay");
        Self {
            map,
            url: url.to_string(),
            _server: Box::new(server),
        }
    }

    fn base() -> IrohSettings {
        IrohSettings::new(None, true).expect("settings")
    }

    /// A sidecar whose iroh endpoint is configured by `client`.
    pub async fn rig(client: &IrohSettings) -> Rig {
        Rig::start_with(|dir| iroh_opener(dir, client)).await
    }

    /// Like [`Self::rig`] in an existing data dir.
    pub async fn rig_in(dir: &Path, client: &IrohSettings) -> Rig {
        Rig::start_in_with(dir, |dir| iroh_opener(dir, client)).await
    }

    /// The relay's `https` URL.
    #[must_use]
    pub fn relay_url(&self) -> &str {
        &self.url
    }

    /// Reaches only the local relay.
    #[must_use]
    pub fn relayed(&self) -> IrohSettings {
        let map = self.map.clone();
        Self::base().with_tuning(move |builder| {
            trust_local(builder.relay_mode(RelayMode::Custom(map.clone())))
        })
    }

    /// Like [`Self::relayed`] without any IP socket, so the relay is the only possible path.
    #[must_use]
    pub fn relay_only(&self) -> IrohSettings {
        let map = self.map.clone();
        Self::base().with_tuning(move |builder| {
            let builder = builder.relay_mode(RelayMode::Custom(map.clone()));
            trust_local(builder).clear_ip_transports()
        })
    }

    /// No relay and no lookup: peers need each other's socket addresses.
    #[must_use]
    pub fn offline() -> IrohSettings {
        Self::base().with_tuning(|builder| {
            builder
                .relay_mode(RelayMode::Disabled)
                .clear_address_lookup()
        })
    }
}
