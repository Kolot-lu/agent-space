//! `session/load` support for the fake agent.
//!
//! When `FAKE_ACP_STATE_DIR` is set the agent advertises `loadSession`, writes one transcript file
//! per session id (one line per prompt) and replays it as `session/update` notifications when the
//! session is loaded again. An id without a transcript is rejected like an unknown session.

use agent_client_protocol::v1::schema::{
    ContentBlock, ContentChunk, LoadSessionRequest, LoadSessionResponse, SessionId,
    SessionNotification, SessionUpdate, TextContent,
};
use agent_client_protocol::{Client, Error, Result};
use std::io::Write;
use std::path::PathBuf;

const STATE_DIR_ENV: &str = "FAKE_ACP_STATE_DIR";

/// Whether this run persists sessions (and so supports `session/load`).
pub(crate) fn enabled() -> bool {
    std::env::var_os(STATE_DIR_ENV).is_some()
}

fn transcript_path(session_id: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os(STATE_DIR_ENV)?);
    let name: String = session_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    Some(dir.join(format!("{name}.transcript")))
}

/// Creates an empty transcript for a session started with `session/new`.
pub(crate) fn record_session(session_id: &str) {
    if let Some(path) = transcript_path(session_id)
        && !path.exists()
    {
        let _ = std::fs::write(path, "");
    }
}

/// Appends one prompt to the session transcript.
pub(crate) fn record_prompt(session_id: &str, text: &str) {
    let Some(path) = transcript_path(session_id) else {
        return;
    };
    let line = format!("{}\n", text.replace('\n', " "));
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

fn read_transcript(session_id: &str) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(transcript_path(session_id)?).ok()?;
    Some(text.lines().map(str::to_owned).collect())
}

/// Answers `session/load`: replays the transcript, then responds. Unknown ids get an error.
pub(crate) fn handle_load(
    request: &LoadSessionRequest,
    responder: agent_client_protocol::v1::Responder<LoadSessionResponse>,
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
) -> Result<()> {
    let id = request.session_id.0.to_string();
    let Some(lines) = read_transcript(&id) else {
        return responder
            .respond_with_error(Error::invalid_params().data(format!("unknown session {id}")));
    };
    for line in lines {
        replay_chunk(cx, &request.session_id, &line, true)?;
        replay_chunk(cx, &request.session_id, &format!("replayed: {line}"), false)?;
    }
    responder.respond(LoadSessionResponse::new())
}

fn replay_chunk(
    cx: &agent_client_protocol::v1::ConnectionTo<Client>,
    session_id: &SessionId,
    text: &str,
    from_user: bool,
) -> Result<()> {
    let chunk = ContentChunk::new(ContentBlock::Text(TextContent::new(text.to_owned())));
    let update = if from_user {
        SessionUpdate::UserMessageChunk(chunk)
    } else {
        SessionUpdate::AgentMessageChunk(chunk)
    };
    cx.send_notification(SessionNotification::new(session_id.clone(), update))
}
