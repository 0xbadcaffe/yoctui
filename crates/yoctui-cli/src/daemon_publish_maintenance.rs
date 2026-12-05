//! Daemon publish maintenance.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_maintenance_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_maintenance::DaemonMaintenanceEvent,
) -> Result<()> {
    use daemon_maintenance::DaemonMaintenanceEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = match &event {
        DaemonMaintenanceEvent::Started { job_id, .. }
        | DaemonMaintenanceEvent::Output { job_id, .. }
        | DaemonMaintenanceEvent::Completed { job_id, .. }
        | DaemonMaintenanceEvent::Failed { job_id, .. }
        | DaemonMaintenanceEvent::Cancelled { job_id, .. }
        | DaemonMaintenanceEvent::Lost { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "Maintenance".into());
    let job_changed = |label, lifecycle, exit_code| {
        job_event(job_id, JobKind::Maintenance, label, lifecycle, exit_code)
    };
    let mapped = match event {
        DaemonMaintenanceEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonMaintenanceEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("maintenance:{stream:?}"),
            matches!(stream, yoctui_model::MaintenanceOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonMaintenanceEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonMaintenanceEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonMaintenanceEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonMaintenanceEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
