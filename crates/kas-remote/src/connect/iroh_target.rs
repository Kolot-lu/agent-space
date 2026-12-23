//! The parsed form of a `Transport::Iroh` and its validation.

use super::transport::TransportError;
use crate::endpoint::parse_relay;
use iroh::{EndpointAddr, EndpointId, RelayUrl};
use kas_domain::ClientKey;
use kas_protocol::Transport;
use std::net::SocketAddr;

/// Where to find a daemon over iroh.
pub(crate) struct IrohTarget {
    pub(crate) id: EndpointId,
    pub(crate) relay: Option<RelayUrl>,
    pub(crate) addrs: Vec<SocketAddr>,
}

fn invalid(what: &str) -> TransportError {
    TransportError(format!("the iroh {what} is not valid"))
}

impl IrohTarget {
    /// The address iroh dials: the id with the relay and the known sockets.
    pub(crate) fn addr(&self) -> EndpointAddr {
        let mut addr = EndpointAddr::new(self.id);
        if let Some(relay) = &self.relay {
            addr = addr.with_relay_url(relay.clone());
        }
        for ip in &self.addrs {
            addr = addr.with_ip_addr(*ip);
        }
        addr
    }

    /// Validates the key, the relay (https only) and every address.
    pub(crate) fn parse(transport: &Transport) -> Result<Self, TransportError> {
        let Transport::Iroh {
            endpoint_id,
            relay,
            addrs,
        } = transport
        else {
            return Err(TransportError("not an iroh transport".into()));
        };
        let id = parse_id(endpoint_id.trim()).ok_or_else(|| invalid("endpoint id"))?;
        let relay = relay
            .as_deref()
            .map(parse_relay)
            .transpose()
            .map_err(|_| TransportError("the iroh relay must be an https:// URL".into()))?;
        let addrs = addrs
            .iter()
            .map(|text| text.parse().map_err(|_| invalid("address")))
            .collect::<Result<_, _>>()?;
        Ok(Self { id, relay, addrs })
    }
}

/// Accepts iroh's own text form (hex or base32) and the base64 form `kas` shows for keys.
fn parse_id(text: &str) -> Option<EndpointId> {
    if let Ok(id) = text.parse() {
        return Some(id);
    }
    let key = ClientKey::from_b64(text).ok()?;
    EndpointId::from_bytes(key.as_bytes()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceKeys;

    fn transport(id: &str, relay: Option<&str>, addrs: &[&str]) -> Transport {
        Transport::Iroh {
            endpoint_id: id.into(),
            relay: relay.map(Into::into),
            addrs: addrs.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    #[test]
    fn both_text_forms_of_a_key_name_the_same_endpoint() {
        let key = DeviceKeys::from_seed(&[3; 32]).public_key();
        let id = EndpointId::from_bytes(key.as_bytes()).expect("id");
        let hex = IrohTarget::parse(&transport(&id.to_string(), None, &[])).expect("iroh form");
        let b64 = IrohTarget::parse(&transport(&key.to_b64(), None, &[])).expect("b64 form");
        assert_eq!(hex.id, b64.id);
        assert_eq!(hex.id, id);
    }

    #[test]
    fn bad_keys_relays_and_addresses_are_refused() {
        let key = DeviceKeys::from_seed(&[3; 32]).public_key().to_b64();
        for bad in [
            transport("nonsense", None, &[]),
            transport(&key, Some("http://relay.example.invalid"), &[]),
            transport(&key, None, &["not an address"]),
        ] {
            assert!(IrohTarget::parse(&bad).is_err(), "{bad:?}");
        }
        let good = transport(
            &key,
            Some("https://relay.example.invalid"),
            &["10.0.0.2:4000"],
        );
        assert!(IrohTarget::parse(&good).is_ok());
    }
}
