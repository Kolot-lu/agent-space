//! The direct transport: a `ws(s)://host:port` link over a VPN or LAN.

use super::forward::{DirectDial, TunnelForwards};
use super::transport::{OpenedTransport, TransportError, TransportOpener};
use kas_protocol::{ConnectPath, Transport};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use url::{Host, Url};

/// Opens `Direct` transports and refuses everything else.
#[derive(Debug, Default, Clone, Copy)]
pub struct DirectOpener;

#[async_trait::async_trait]
impl TransportOpener for DirectOpener {
    async fn open(&self, transport: &Transport) -> Result<OpenedTransport, TransportError> {
        match transport {
            Transport::Direct { url } => {
                let url = ui_url(url)?;
                let forwarder = TunnelForwards::new(DirectDial::new(&url));
                let opened = OpenedTransport::new(url, ConnectPath::Direct, ());
                Ok(opened.with_forwarder(Arc::new(forwarder)))
            }
            Transport::Ssh { .. } => Err(TransportError(
                "ssh transport is not available in this build".into(),
            )),
            Transport::Iroh { .. } => Err(TransportError(
                "iroh transport is not available in this build".into(),
            )),
        }
    }
}

/// Validates a direct URL and returns its `/ui` address.
///
/// Plain `ws://` is allowed only for loopback and private or VPN address ranges.
///
/// # Errors
/// [`TransportError`] for an unparsable URL, a wrong scheme or `ws://` to a public host.
pub(crate) fn ui_url(text: &str) -> Result<String, TransportError> {
    let mut url = Url::parse(text).map_err(|_| TransportError("not a valid URL".into()))?;
    let secure = match url.scheme() {
        "ws" => false,
        "wss" => true,
        _ => return Err(TransportError("use a ws:// or wss:// URL".into())),
    };
    let Some(host) = url.host() else {
        return Err(TransportError("the URL has no host".into()));
    };
    if !secure && !private_host(&host) {
        return Err(TransportError(
            "ws:// is only allowed for private, VPN or loopback addresses; use wss://".into(),
        ));
    }
    url.set_path("/ui");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url.into())
}

fn private_host(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => name.eq_ignore_ascii_case("localhost"),
        Host::Ipv4(ip) => private_v4(*ip),
        Host::Ipv6(ip) => private_v6(*ip),
    }
}

fn private_v4(ip: Ipv4Addr) -> bool {
    // 100.64.0.0/10 is carrier-grade NAT space used by common mesh VPNs.
    let cgnat = ip.octets()[0] == 100 && (ip.octets()[1] & 0xc0) == 64;
    ip.is_loopback() || ip.is_private() || ip.is_link_local() || cgnat
}

fn private_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return private_v4(mapped);
    }
    let unique_local = (ip.segments()[0] & 0xfe00) == 0xfc00;
    let link_local = (ip.segments()[0] & 0xffc0) == 0xfe80;
    ip.is_loopback() || unique_local || link_local
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_ws_is_limited_to_private_ranges() {
        for ok in [
            "ws://127.0.0.1:7420",
            "ws://localhost:7420",
            "ws://10.0.0.2:7420",
            "ws://192.168.1.5:7420",
            "ws://172.16.0.9:7420",
            "ws://100.64.1.1:7420",
            "ws://[::1]:7420",
            "ws://[fd00::2]:7420",
        ] {
            assert!(ui_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "ws://203.0.113.9:7420",
            "ws://example.invalid:7420",
            "ws://100.128.0.1:7420",
            "ws://[2001:db8::1]:7420",
            "http://10.0.0.2",
            "nonsense",
        ] {
            assert!(ui_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn wss_is_allowed_anywhere_and_the_path_becomes_ui() {
        assert_eq!(
            ui_url("wss://example.invalid:7420/x?y=1").expect("url"),
            "wss://example.invalid:7420/ui"
        );
        assert_eq!(
            ui_url("ws://10.0.0.2:7420").expect("url"),
            "ws://10.0.0.2:7420/ui"
        );
    }
}
