//! Daemon publish wic.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_wic_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_wic::DaemonWicEvent,
) -> Result<()> {
    use daemon_wic::DaemonWicEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = match &event {
        DaemonWicEvent::Started { job_id, .. }
        | DaemonWicEvent::Output { job_id, .. }
        | DaemonWicEvent::Completed { job_id, .. }
        | DaemonWicEvent::Failed { job_id, .. }
        | DaemonWicEvent::Cancelled { job_id, .. }
        | DaemonWicEvent::Lost { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "Wic".into());
    let job_changed =
        |label, lifecycle, exit_code| job_event(job_id, JobKind::Wic, label, lifecycle, exit_code);
    let mapped = match event {
        DaemonWicEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonWicEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("wic:{stream:?}"),
            matches!(stream, yoctui_bitbake::WicRunnerOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonWicEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, Some(exit_code))
        }
        DaemonWicEvent::Failed {
            exit_code, message, ..
        } => job_changed(
            format!("{label}: {message}"),
            LifecycleState::Failed,
            exit_code,
        ),
        DaemonWicEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonWicEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
