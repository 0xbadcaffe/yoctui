//! Daemon publish devtool.
use super::*;
use crate::daemon_publish_job::{job_event, job_output_event};

pub(crate) fn publish_daemon_devtool_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_devtool::DaemonDevtoolEvent,
) -> Result<()> {
    use daemon_devtool::DaemonDevtoolEvent;
    use yoctui_protocol::daemon::{DaemonEvent, JobKind, LifecycleState};
    if let DaemonDevtoolEvent::Status(status) = event {
        journal.publish(DaemonEvent::DevtoolStatusChanged(Box::new(
            yoctui_app::devtool_status_to_protocol(&status),
        )))?;
        return Ok(());
    }
    let job_id = event
        .job_id()
        .expect("non-status Devtool event has a job identity");
    let existing = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .cloned();
    let label = existing
        .as_ref()
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "Devtool".into());
    let job_changed = |label, lifecycle, exit_code| {
        job_event(job_id, JobKind::Devtool, label, lifecycle, exit_code)
    };
    let mapped = match event {
        DaemonDevtoolEvent::Status(_) => unreachable!("status returned before job mapping"),
        DaemonDevtoolEvent::Started { label, .. } => {
            job_changed(label, LifecycleState::Running, None)
        }
        DaemonDevtoolEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("devtool:{stream:?}"),
            matches!(stream, yoctui_bitbake::DevtoolOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonDevtoolEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonDevtoolEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonDevtoolEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonDevtoolEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
