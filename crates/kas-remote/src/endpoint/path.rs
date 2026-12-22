//! Which kind of path an iroh connection currently uses.

use iroh::TransportAddr;
use iroh::endpoint::Connection;
use kas_protocol::ConnectPath;

/// A selected IP path is direct; anything else (a relay) is relayed.
pub(crate) fn connect_path(selected: &TransportAddr) -> ConnectPath {
    if selected.is_ip() {
        ConnectPath::IrohDirect
    } else {
        ConnectPath::IrohRelayed
    }
}

/// The path in use right now; a connection that has not picked one yet counts as relayed.
pub(crate) fn current_path(conn: &Connection) -> ConnectPath {
    let paths = conn.paths();
    let selected = paths.iter().find(iroh::endpoint::Path::is_selected);
    selected.map_or(ConnectPath::IrohRelayed, |path| {
        connect_path(path.remote_addr())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_paths_are_direct_and_relay_paths_are_relayed() {
        let ip = TransportAddr::Ip("127.0.0.1:1".parse().unwrap());
        let relay = TransportAddr::Relay("https://relay.example.invalid".parse().unwrap());
        assert_eq!(connect_path(&ip), ConnectPath::IrohDirect);
        assert_eq!(connect_path(&relay), ConnectPath::IrohRelayed);
    }
}
