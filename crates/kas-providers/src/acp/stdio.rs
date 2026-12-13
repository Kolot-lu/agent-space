//! Tokio child stdio → ACP [`ByteStreams`] transport.
//!
//! `agent-client-protocol` speaks `futures::io::{AsyncRead, AsyncWrite}`; tokio pipes do not.
//! This module is the thin bridge so we can spawn with `tokio::process` as required by the
//! providers task (a shared process runner will replace direct spawning later).

use agent_client_protocol::ByteStreams;
use futures::io::{AsyncRead, AsyncWrite};
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead as TokioAsyncRead, AsyncWrite as TokioAsyncWrite};
use tokio::process::{ChildStdin, ChildStdout};

/// Builds an ACP transport over a child's stdin (write) and stdout (read).
#[must_use]
pub(crate) fn child_byte_streams(
    stdin: ChildStdin,
    stdout: ChildStdout,
) -> ByteStreams<TokioWriteCompat, TokioReadCompat> {
    ByteStreams::new(TokioWriteCompat(stdin), TokioReadCompat(stdout))
}

/// `futures::AsyncRead` adapter for [`ChildStdout`].
pub(crate) struct TokioReadCompat(ChildStdout);

impl AsyncRead for TokioReadCompat {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        let mut read_buf = tokio::io::ReadBuf::new(buf);
        match Pin::new(&mut self.0).poll_read(cx, &mut read_buf) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(read_buf.filled().len())),
            Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
            Poll::Pending => Poll::Pending,
        }
    }
}

/// `futures::AsyncWrite` adapter for [`ChildStdin`].
pub(crate) struct TokioWriteCompat(ChildStdin);

impl AsyncWrite for TokioWriteCompat {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}
