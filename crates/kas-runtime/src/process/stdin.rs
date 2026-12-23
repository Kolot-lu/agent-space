//! Child stdin owned by a writer task.
//!
//! The pipe belongs to a spawned task rather than to the handle, so it closes as soon as the
//! handle is dropped or the tokio runtime drops its tasks. A handle that outlives its runtime
//! (held by a reference cycle elsewhere) therefore cannot keep the child alive on an open stdin.
//! That matters on Windows: there tokio reads child pipes on the blocking pool, and dropping a
//! runtime waits for those reads, which end only when the child exits.

use crate::RuntimeError;
use std::io;
use tokio::io::AsyncWriteExt;
use tokio::process::ChildStdin;
use tokio::sync::{Mutex, mpsc, oneshot};

enum Request {
    Write(Vec<u8>, oneshot::Sender<io::Result<()>>),
    Close(oneshot::Sender<()>),
}

/// Writes to and closes a child's stdin through its writer task.
pub(super) struct StdinPipe {
    /// `None` when stdin is not piped or was closed. The lock serializes writers.
    requests: Mutex<Option<mpsc::Sender<Request>>>,
}

impl StdinPipe {
    /// Starts the writer task for `stdin` (on the current tokio runtime) when it is piped.
    pub(super) fn new(stdin: Option<ChildStdin>) -> Self {
        let requests = stdin.map(|stdin| {
            let (tx, rx) = mpsc::channel(1);
            tokio::spawn(run_writer(stdin, rx));
            tx
        });
        Self {
            requests: Mutex::new(requests),
        }
    }

    /// Writes all of `bytes` and flushes.
    ///
    /// # Errors
    /// Returns [`RuntimeError`] when stdin is not piped, already closed, or the pipe broke.
    pub(super) async fn write(&self, bytes: &[u8]) -> Result<(), RuntimeError> {
        let guard = self.requests.lock().await;
        let requests = guard.as_ref().ok_or_else(closed)?;
        let (ack, done) = oneshot::channel();
        requests
            .send(Request::Write(bytes.to_vec(), ack))
            .await
            .map_err(|_| closed())?;
        done.await
            .map_err(|_| closed())?
            .map_err(|source| RuntimeError::io("write child stdin", source))
    }

    /// Closes stdin (the child reads EOF) and returns once the pipe is closed. Idempotent.
    pub(super) async fn close(&self) {
        let Some(requests) = self.requests.lock().await.take() else {
            return;
        };
        let (ack, done) = oneshot::channel();
        if requests.send(Request::Close(ack)).await.is_ok() {
            let _ = done.await;
        }
    }
}

fn closed() -> RuntimeError {
    RuntimeError::message("child stdin is not piped or already closed")
}

/// Serves requests until a close, a failed write, or the last sender is gone; dropping
/// `stdin` on return closes the pipe.
async fn run_writer(mut stdin: ChildStdin, mut requests: mpsc::Receiver<Request>) {
    while let Some(request) = requests.recv().await {
        match request {
            Request::Write(bytes, ack) => {
                let result = write_flush(&mut stdin, &bytes).await;
                let failed = result.is_err();
                let _ = ack.send(result);
                if failed {
                    return;
                }
            }
            Request::Close(ack) => {
                let _ = stdin.shutdown().await;
                drop(stdin);
                let _ = ack.send(());
                return;
            }
        }
    }
    let _ = stdin.shutdown().await;
}

async fn write_flush(stdin: &mut ChildStdin, bytes: &[u8]) -> io::Result<()> {
    stdin.write_all(bytes).await?;
    stdin.flush().await
}
