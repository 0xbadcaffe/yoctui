//! Daemon publish sdk.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_sdk_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_sdk::DaemonSdkEvent,
) -> Result<()> {
    use daemon_sdk::DaemonSdkEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = event.job_id();
    let existing = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .cloned();
    let label = existing
        .map(|job| job.label)
        .unwrap_or_else(|| "SDK".into());
    let job_changed =
        |label, lifecycle, exit_code| job_event(job_id, JobKind::Sdk, label, lifecycle, exit_code);
    let mapped = match event {
        DaemonSdkEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonSdkEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("sdk:{stream:?}"),
            matches!(stream, yoctui_model::SdkOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonSdkEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonSdkEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonSdkEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonSdkEvent::TimedOut { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonSdkEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
