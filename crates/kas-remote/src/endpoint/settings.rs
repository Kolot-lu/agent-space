//! How an endpoint reaches relays: the n0 defaults, a self-hosted relay, or none at all.

use crate::DeviceKeys;
use iroh::endpoint::{Builder, presets};
use iroh::{RelayConfig, RelayMode, RelayUrl, defaults};
use std::fmt;
use std::sync::Arc;

/// Failure to configure or start an endpoint.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IrohError {
    /// The relay setting is not an `https` URL.
    #[error("the relay must be an https:// URL")]
    RelayUrl,
    /// The endpoint could not bind.
    #[error("could not start the iroh endpoint: {0}")]
    Bind(String),
}

/// A last-moment change to the endpoint builder (used by tests for a local relay).
#[derive(Clone)]
pub(crate) struct Tune(Arc<dyn Fn(Builder) -> Builder + Send + Sync>);

/// Relay choice for one endpoint.
#[derive(Clone, Default)]
pub struct IrohSettings {
    relay: Option<RelayUrl>,
    no_default_relays: bool,
    tune: Option<Tune>,
}

impl fmt::Debug for IrohSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IrohSettings")
            .field("relay", &self.relay.as_ref().map(ToString::to_string))
            .field("no_default_relays", &self.no_default_relays)
            .finish_non_exhaustive()
    }
}

/// Parses a relay setting; only `https` is accepted.
pub(crate) fn parse_relay(text: &str) -> Result<RelayUrl, IrohError> {
    let url: RelayUrl = text.parse().map_err(|_| IrohError::RelayUrl)?;
    if url.scheme() == "https" {
        Ok(url)
    } else {
        Err(IrohError::RelayUrl)
    }
}

impl IrohSettings {
    /// `relay` is a self-hosted relay; `no_default_relays` drops the n0 relays and the n0
    /// address lookup, so only `relay` (if any) is used.
    ///
    /// # Errors
    /// [`IrohError::RelayUrl`] when `relay` is not an `https` URL.
    pub fn new(relay: Option<&str>, no_default_relays: bool) -> Result<Self, IrohError> {
        Ok(Self {
            relay: relay.map(parse_relay).transpose()?,
            no_default_relays,
            tune: None,
        })
    }

    pub(crate) fn from_parts(
        relay: Option<RelayUrl>,
        no_default_relays: bool,
        tune: Option<Tune>,
    ) -> Self {
        Self {
            relay,
            no_default_relays,
            tune,
        }
    }

    /// The configured self-hosted relay.
    #[must_use]
    pub fn relay(&self) -> Option<&RelayUrl> {
        self.relay.as_ref()
    }

    /// Applies `change` to every endpoint built from these settings (test relays and the like).
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn with_tuning(
        mut self,
        change: impl Fn(Builder) -> Builder + Send + Sync + 'static,
    ) -> Self {
        self.tune = Some(Tune(Arc::new(change)));
        self
    }

    #[cfg(feature = "testing")]
    pub(crate) fn tune(&self) -> Option<Tune> {
        self.tune.clone()
    }

    /// An endpoint builder whose id is the public key of `keys`.
    pub(crate) fn builder(&self, keys: &DeviceKeys, alpns: Vec<Vec<u8>>) -> Builder {
        let preset = if self.no_default_relays {
            Builder::new(presets::Minimal)
        } else {
            Builder::new(presets::N0)
        };
        let mut builder = preset.secret_key(keys.endpoint_secret()).alpns(alpns);
        if let Some(mode) = self.relay_mode() {
            builder = builder.relay_mode(mode);
        }
        match &self.tune {
            Some(Tune(change)) => change(builder),
            None => builder,
        }
    }

    /// `None` keeps what the preset chose (the n0 relays).
    fn relay_mode(&self) -> Option<RelayMode> {
        let own = self.relay.as_ref().map(|url| {
            let config = Arc::new(RelayConfig::new(url.clone(), None));
            (url.clone(), config)
        });
        match (own, self.no_default_relays) {
            (None, false) => None,
            (None, true) => Some(RelayMode::Disabled),
            (Some((url, config)), no_default) => {
                let map = if no_default {
                    iroh::RelayMap::empty()
                } else {
                    defaults::prod::default_relay_map()
                };
                map.insert(url, config);
                Some(RelayMode::Custom(map))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_relays_are_accepted() {
        assert!(IrohSettings::new(Some("https://relay.example.invalid"), false).is_ok());
        for bad in [
            "http://relay.example.invalid",
            "nonsense",
            "wss://x.invalid",
        ] {
            assert_eq!(
                IrohSettings::new(Some(bad), false).unwrap_err(),
                IrohError::RelayUrl
            );
        }
    }

    #[test]
    fn relay_modes_follow_the_flags() {
        let mode = |relay, no_default| IrohSettings::new(relay, no_default).unwrap().relay_mode();
        assert!(mode(None, false).is_none());
        assert!(matches!(mode(None, true), Some(RelayMode::Disabled)));
        let own = "https://relay.example.invalid";
        let Some(RelayMode::Custom(only)) = mode(Some(own), true) else {
            panic!("custom expected");
        };
        assert_eq!(only.len(), 1);
        let Some(RelayMode::Custom(both)) = mode(Some(own), false) else {
            panic!("custom expected");
        };
        assert!(both.len() > 1);
    }
}
