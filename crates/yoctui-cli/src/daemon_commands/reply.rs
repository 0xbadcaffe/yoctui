//! Wait for a one-shot CLI response while a busy daemon streams unrelated events.
use anyhow::{Context, Result, bail, ensure};
use std::time::{Duration, Instant};
use yoctui_protocol::{daemon::*, daemon_ipc::DaemonConnection};

const MAX_INTERLEAVED_MESSAGES: usize = 4096;
const RECEIVE_DEADLINE: Duration = Duration::from_secs(10);

pub(crate) fn response(connection: &mut DaemonConnection, command: &str) -> Result<ServerMessage> {
    let deadline = Instant::now() + RECEIVE_DEADLINE;
    for _ in 0..MAX_INTERLEAVED_MESSAGES {
        let remaining = deadline.saturating_duration_since(Instant::now());
        ensure!(
            !remaining.is_zero(),
            "daemon {command} reply deadline exceeded; inspect daemon status before retrying"
        );
        connection.set_read_timeout(Some(remaining))?;
        match connection.receive::<ServerMessage>()
            .with_context(|| format!("daemon {command} reply unavailable; submission may have been accepted, inspect daemon status before retrying"))? {
            ServerMessage::Event(_) | ServerMessage::Snapshot(_) | ServerMessage::ResyncRequired { .. } => {},
            ServerMessage::Ping { nonce, .. } => connection.send(&ClientMessage::Pong { nonce })?,
            ServerMessage::Error(error) => bail!("daemon {command} protocol error {:?}: {}", error.code, error.message),
            message => return Ok(message),
        }
    }
    bail!(
        "daemon {command} reply exceeded the interleaved-event bound; inspect daemon status before retrying"
    )
}

pub(super) fn session_termination(
    message: ServerMessage,
    expected: RequestId,
) -> Result<CommandOutcome> {
    let ServerMessage::CommandResult(result) = message else {
        bail!("unexpected daemon response to session termination");
    };
    ensure!(
        result.request_id == expected,
        "session termination reply belongs to a different request"
    );
    match result.outcome {
        outcome @ (CommandOutcome::Accepted | CommandOutcome::Completed) => Ok(outcome),
        CommandOutcome::Rejected { code, message, .. } => {
            bail!("session termination rejected ({code:?}): {message}")
        }
        CommandOutcome::ConfirmationRequired { .. } => {
            bail!("session termination needs confirmation")
        }
        _ => bail!("unexpected metadata reply to session termination"),
    }
}
