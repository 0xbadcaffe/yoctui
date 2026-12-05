//! Daemon publish qemu.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_qemu_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_qemu::DaemonQemuEvent,
) -> Result<()> {
    use daemon_qemu::DaemonQemuEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = match &event {
        DaemonQemuEvent::Started { job_id, .. }
        | DaemonQemuEvent::Output { job_id, .. }
        | DaemonQemuEvent::Completed { job_id, .. }
        | DaemonQemuEvent::Failed { job_id, .. }
        | DaemonQemuEvent::Cancelled { job_id, .. }
        | DaemonQemuEvent::Lost { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "QEMU".into());
    let job_changed =
        |label, lifecycle, exit_code| job_event(job_id, JobKind::Qemu, label, lifecycle, exit_code);
    let mapped = match event {
        DaemonQemuEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonQemuEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("qemu:{stream:?}"),
            matches!(stream, yoctui_bitbake::QemuRunnerOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonQemuEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, Some(exit_code))
        }
        DaemonQemuEvent::Failed {
            exit_code, message, ..
        } => job_changed(
            format!("{label}: {message}"),
            LifecycleState::Failed,
            exit_code,
        ),
        DaemonQemuEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonQemuEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
