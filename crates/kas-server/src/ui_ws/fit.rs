//! Keeps every outbound frame below what the app accepts.
//!
//! The app's WebSocket closes the connection on a message over 8 MiB. It then reconnects and
//! asks for the same data again, so one oversized reply would cut it off from the daemon.

use kas_protocol::{ApiError, ErrorCode, Outcome, ServerMessage};

/// Largest text frame sent to the app.
pub(super) const MAX_FRAME_BYTES: usize = 7 * 1024 * 1024;

/// The JSON of `message`. A reply over `max` becomes a failure of that request, an event over
/// `max` is dropped (`None`).
pub(super) fn frame(message: &ServerMessage, max: usize) -> Option<String> {
    let payload = encode(message)?;
    if payload.len() <= max {
        return Some(payload);
    }
    let bytes = payload.len();
    let ServerMessage::Response { id, .. } = message else {
        tracing::warn!(bytes, "dropped an event too large for the app");
        return None;
    };
    tracing::warn!(bytes, request = ?id, "refused a reply too large for the app");
    encode(&ServerMessage::Response {
        id: *id,
        outcome: Outcome::Failure {
            error: ApiError {
                code: ErrorCode::Internal,
                message: format!("the reply is too large to send ({} MiB)", bytes >> 20),
            },
        },
    })
}

fn encode(message: &ServerMessage) -> Option<String> {
    match serde_json::to_string(message) {
        Ok(payload) => Some(payload),
        Err(err) => {
            tracing::warn!(%err, "could not encode a message for the app");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::{MAX_FRAME_BYTES, frame};
    use kas_protocol::{ApiError, ErrorCode, Outcome, RequestId, ServerMessage};

    fn reply(text: &str) -> ServerMessage {
        ServerMessage::Response {
            id: RequestId(7),
            outcome: Outcome::Failure {
                error: ApiError {
                    code: ErrorCode::NotFound,
                    message: text.to_owned(),
                },
            },
        }
    }

    #[test]
    fn a_reply_that_fits_is_sent_unchanged() {
        let message = reply("gone");
        let sent = frame(&message, MAX_FRAME_BYTES).expect("frame");
        assert_eq!(sent, serde_json::to_string(&message).expect("json"));
    }

    #[test]
    fn a_reply_that_is_too_large_becomes_a_failure_of_the_same_request() {
        let sent = frame(&reply(&"x".repeat(4096)), 1024).expect("frame");
        assert!(sent.len() <= 1024, "{} bytes", sent.len());
        let ServerMessage::Response { id, outcome } =
            serde_json::from_str(&sent).expect("server message")
        else {
            panic!("expected a response: {sent}");
        };
        assert_eq!(id, RequestId(7));
        let Outcome::Failure { error } = outcome else {
            panic!("expected a failure");
        };
        assert_eq!(error.code, ErrorCode::Internal);
        assert!(error.message.contains("too large"), "{}", error.message);
    }

    #[test]
    fn a_message_that_answers_nobody_is_dropped_when_too_large() {
        let message = ServerMessage::Rejected {
            error: ApiError {
                code: ErrorCode::Internal,
                message: "x".repeat(4096),
            },
        };
        assert_eq!(frame(&message, 1024), None);
    }
}
