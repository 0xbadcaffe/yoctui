//! Process output.
use super::*;

pub(crate) const MAX_PROCESS_LINE_BYTES: usize = 1024 * 1024;
pub(crate) const MAX_BRIDGE_STDERR_BYTES: usize = 16 * 1024;
pub(crate) const MAX_DEPENDENCY_GRAPH_FILE_BYTES: u64 = 8 * 1024 * 1024;
pub(crate) const MAX_DEPENDENCY_NODES: usize = 2_000;
pub(crate) const MAX_DEPENDENCY_EDGES: usize = 4_000;
pub(crate) const DEPENDENCY_GRAPH_TIMEOUT: Duration = Duration::from_secs(120);

const SPAWN_ATTEMPTS: usize = 4;
pub(crate) const SPAWN_RETRY_DELAY: Duration = Duration::from_millis(5);

/// Retry only ETXTBSY, before a process exists. Never repeat a running command.
pub async fn spawn_process(
    process: &mut tokio::process::Command,
) -> std::io::Result<tokio::process::Child> {
    for attempt in 1..=SPAWN_ATTEMPTS {
        match process.spawn() {
            Ok(child) => return Ok(child),
            Err(error)
                if attempt < SPAWN_ATTEMPTS && yoctui_utils::is_transient_spawn_error(&error) =>
            {
                tokio::time::sleep(SPAWN_RETRY_DELAY).await;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the bounded spawn loop always returns")
}

#[derive(Debug)]
pub(crate) enum ProcessPipeEvent<S> {
    Output {
        stream: S,
        line: String,
        truncated: bool,
    },
    Failed {
        stream: S,
        message: String,
    },
}

/// Retain the start of each line and drain its remainder before reading the next one.
pub(crate) async fn read_process_pipe<R, S>(
    stream: R,
    kind: S,
    limit: usize,
    sender: tokio::sync::mpsc::Sender<ProcessPipeEvent<S>>,
) where
    R: AsyncRead + Unpin,
    S: Copy,
{
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    let mut truncated = false;
    loop {
        let buffer = match reader.fill_buf().await {
            Ok(buffer) => buffer,
            Err(error) => {
                let _ = sender
                    .send(ProcessPipeEvent::Failed {
                        stream: kind,
                        message: error.to_string(),
                    })
                    .await;
                return;
            }
        };
        if buffer.is_empty() {
            if !bytes.is_empty() || truncated {
                let _ = sender
                    .send(ProcessPipeEvent::Output {
                        stream: kind,
                        line: output_text(&bytes),
                        truncated,
                    })
                    .await;
            }
            return;
        }
        let newline = yoctui_utils::find_byte(buffer, b'\n');
        let take = newline.unwrap_or(buffer.len());
        if !truncated {
            let remaining = limit - bytes.len();
            bytes.extend_from_slice(&buffer[..take.min(remaining)]);
            truncated = take > remaining;
        }
        reader.consume(take + usize::from(newline.is_some()));
        if newline.is_some() {
            if sender
                .send(ProcessPipeEvent::Output {
                    stream: kind,
                    line: output_text(&bytes),
                    truncated,
                })
                .await
                .is_err()
            {
                return;
            }
            bytes.clear();
            truncated = false;
        }
    }
}

pub(crate) async fn read_output<R>(stream: R, sender: tokio::sync::mpsc::Sender<LogEntry>)
where
    R: AsyncRead + Unpin,
{
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    let mut discarding = false;
    while let Ok(buffer) = reader.fill_buf().await {
        if buffer.is_empty() {
            if !bytes.is_empty()
                && !discarding
                && sender
                    .send(classify_output(output_text(&bytes)))
                    .await
                    .is_err()
            {
                break;
            }
            break;
        }
        let newline = yoctui_utils::find_byte(buffer, b'\n');
        let take = newline.unwrap_or(buffer.len());
        if !discarding {
            let room = MAX_PROCESS_LINE_BYTES - bytes.len();
            bytes.extend_from_slice(&buffer[..take.min(room)]);
            if take > room {
                let mut message = output_text(&bytes);
                message.push_str(" [line truncated]");
                if sender.send(classify_output(message)).await.is_err() {
                    break;
                }
                bytes.clear();
                discarding = true;
            }
        }
        reader.consume(take + usize::from(newline.is_some()));
        if newline.is_some() {
            if !discarding
                && sender
                    .send(classify_output(output_text(&bytes)))
                    .await
                    .is_err()
            {
                break;
            }
            bytes.clear();
            discarding = false;
        }
    }
}

pub fn output_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches(['\r', '\n'])
        .into()
}
#[derive(Debug, Error)]
pub enum BackendError {
    #[error("process: {0}")]
    Process(#[from] std::io::Error),
    #[error("protocol: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("bridge: {0}")]
    Bridge(String),
    #[error("signature: {0}")]
    Signature(#[from] SignatureAdapterError),
    #[error("compatibility API: {0}")]
    CompatibilityApi(#[from] BitBakeApiCompatibilityError),
    #[error("backend is not running")]
    NotRunning,
}
