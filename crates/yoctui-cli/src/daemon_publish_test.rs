//! Daemon publish test.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_test_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_test::DaemonTestEvent,
) -> Result<()> {
    use daemon_test::DaemonTestEvent;
    use yoctui_protocol::daemon::{DaemonEvent, JobKind, LifecycleState};
    if let DaemonTestEvent::Snapshot { snapshot, .. } = &event {
        journal.publish(DaemonEvent::TestResults(snapshot.clone()))?;
    }
    let job_id = match &event {
        DaemonTestEvent::Started { job_id, .. }
        | DaemonTestEvent::Output { job_id, .. }
        | DaemonTestEvent::Completed { job_id, .. }
        | DaemonTestEvent::Failed { job_id, .. }
        | DaemonTestEvent::Cancelled { job_id, .. }
        | DaemonTestEvent::TimedOut { job_id, .. }
        | DaemonTestEvent::Lost { job_id, .. }
        | DaemonTestEvent::Snapshot { job_id, .. } => *job_id,
        DaemonTestEvent::Comparison { job_id, .. } => *job_id,
        DaemonTestEvent::JunitCompleted { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "Test".into());
    let job_changed = |label, lifecycle, exit_code| {
        job_event(job_id, JobKind::Testing, label, lifecycle, exit_code)
    };
    let mapped = match event {
        DaemonTestEvent::JunitCompleted {
            success, message, ..
        } => job_changed(
            message.unwrap_or_else(|| "JUnit export".into()),
            if success {
                LifecycleState::Exited
            } else {
                LifecycleState::Failed
            },
            Some(if success { 0 } else { 1 }),
        ),
        DaemonTestEvent::Comparison { diff, .. } => DaemonEvent::TestComparison(diff),
        DaemonTestEvent::Snapshot { .. } => job_changed(label, LifecycleState::Exited, Some(0)),
        DaemonTestEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonTestEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("test:{stream:?}"),
            matches!(stream, yoctui_model::TestOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonTestEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonTestEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonTestEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonTestEvent::TimedOut { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonTestEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
