//! Stream daemon status to a terminal or a short-lived pipeline.
use super::*;
use yoctui_protocol::{
    daemon::{ClientMessage, DaemonBuildEvent, ServerMessage},
    daemon_lifecycle::DaemonRuntimeRecord,
};

pub(super) fn daemon_status() -> Result<()> {
    let record = daemon_is_available()?;
    let socket = yoctui_protocol::daemon_ipc::runtime_paths()?.socket;
    report(&mut io::stdout().lock(), &record, &socket)?;
    Ok(())
}

pub(super) fn report(
    output: &mut impl io::Write,
    record: &DaemonRuntimeRecord,
    socket: &Path,
) -> io::Result<()> {
    // Only stdout errors are handled here. A reader such as head may stop
    // after the first line. Daemon lookup and connection errors are separate.
    match write_status(output, record, socket) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn write_status(
    output: &mut impl io::Write,
    record: &DaemonRuntimeRecord,
    socket: &Path,
) -> io::Result<()> {
    writeln!(output, "status: running")?;
    writeln!(output, "pid: {}", record.pid)?;
    writeln!(
        output,
        "instance: {}",
        format_instance(record.daemon_instance_id)
    )?;
    writeln!(output, "started_unix_ms: {}", record.started_unix_ms)?;
    writeln!(output, "socket: {}", socket.display())?;
    if let Ok((mut connection, snapshot)) = daemon_connection_with_snapshot() {
        // The snapshot is owned locally. Release the subscription before a
        // slow reader or a closed pipe can delay cleanup.
        let _ = connection.send(&ClientMessage::Detach);
        let _ = connection.receive::<ServerMessage>();
        for job in snapshot.jobs {
            writeln!(
                output,
                "job {} {:?} {:?} exit_code={:?}",
                job.id.0, job.lifecycle, job.label, job.exit_code
            )?;
        }
        for event in &snapshot.build_events {
            match event {
                DaemonBuildEvent::Reset { targets } => {
                    writeln!(output, "build targets: {}", targets.join(" "))?;
                }
                DaemonBuildEvent::CommandFailed { code, message } => {
                    writeln!(output, "build error {code}: {message}")?;
                }
                DaemonBuildEvent::Completed {
                    success, exit_code, ..
                } => {
                    writeln!(
                        output,
                        "build completed success={success} exit_code={exit_code:?}"
                    )?;
                }
                _ => {}
            }
        }
        for log in snapshot.recent_logs.iter().rev().take(8).rev() {
            writeln!(
                output,
                "log {:?} {}: {}",
                log.severity, log.source, log.message
            )?;
        }
    }
    output.flush()
}
