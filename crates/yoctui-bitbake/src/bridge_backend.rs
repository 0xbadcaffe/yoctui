//! Bridge backend.

include!("bridge_backend/types_and_stderr.rs");

#[cfg(test)]
#[path = "tests/bridge_local_api_scope.rs"]
mod local_api_scope_tests;

include!("bridge_backend/process_lifecycle.rs");

include!("bridge_backend/event_mapping.rs");

include!("bridge_backend/dependency_graph.rs");

include!("bridge_backend/backend_api.rs");

// A daemon command can win select! between reads. Only consume bytes after
// transferring them to the persistent framer, never a future-local buffer.
async fn read_bridge_line<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    framer: &mut yoctui_protocol::LineFramer,
) -> Result<Option<Vec<u8>>, BackendError> {
    loop {
        let mut available = reader.fill_buf().await?;
        let len = available.len();
        if len == 0 {
            return match framer.pending_len() {
                0 => Ok(None),
                n => Err(ProtocolError::Incomplete(n).into()),
            };
        }
        let line = framer.take_line(&mut available);
        let consumed = len - available.len();
        reader.consume(consumed);
        if let Some(line) = line? {
            return Ok(Some(line));
        }
    }
}

#[cfg(test)]
#[path = "tests/bridge_framing.rs"]
mod bridge_framing;
