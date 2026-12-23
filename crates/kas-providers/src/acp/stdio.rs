//! Provider process stdio → ACP line transport.
//!
//! `agent-client-protocol` takes a `Sink<String>` of outgoing JSON lines and a
//! `Stream<io::Result<String>>` of incoming ones. Both are thin adapters over the process
//! port: outgoing lines go to `write_stdin` with a trailing newline, incoming lines come from
//! `next_line` (stdout only).

use agent_client_protocol::Lines;
use futures::{Sink, Stream};
use kas_app::PipedProcess;
use std::io;
use std::sync::Arc;

/// Builds an ACP transport over a provider process's stdin (write) and stdout (read).
pub(crate) fn process_lines(
    process: &Arc<dyn PipedProcess>,
) -> Lines<
    impl Sink<String, Error = io::Error> + Send + 'static,
    impl Stream<Item = io::Result<String>> + Send + 'static,
> {
    let outgoing = futures::sink::unfold(
        Arc::clone(process),
        |process, mut line: String| async move {
            line.push('\n');
            process
                .write_stdin(line.as_bytes())
                .await
                .map_err(|err| io::Error::new(io::ErrorKind::BrokenPipe, err.to_string()))?;
            Ok::<_, io::Error>(process)
        },
    );
    let incoming = futures::stream::unfold(Arc::clone(process), |process| async move {
        let line = process.next_line().await?;
        Some((Ok(line), process))
    });
    Lines::new(outgoing, incoming)
}
