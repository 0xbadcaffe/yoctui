//! Daemon publish qa.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_qa_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_qa::DaemonQaEvent,
) -> Result<()> {
    use daemon_qa::DaemonQaEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = match &event {
        DaemonQaEvent::Started { job_id, .. }
        | DaemonQaEvent::Output { job_id, .. }
        | DaemonQaEvent::Completed { job_id, .. }
        | DaemonQaEvent::Failed { job_id, .. }
        | DaemonQaEvent::Cancelled { job_id, .. }
        | DaemonQaEvent::Lost { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "QA layer check".into());
    let job_changed =
        |label, lifecycle, exit_code| job_event(job_id, JobKind::Qa, label, lifecycle, exit_code);
    let mapped = match event {
        DaemonQaEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonQaEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("qa:{stream:?}"),
            matches!(stream, yoctui_model::QaOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonQaEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonQaEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonQaEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonQaEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}

#[cfg(unix)]
pub(crate) fn publish_daemon_qa_report_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_qa::DaemonQaReportEvent,
) -> Result<()> {
    use daemon_qa::DaemonQaReportEvent;
    use yoctui_protocol::daemon::{DaemonEvent, JobKind, LifecycleState};
    let (job_id, generation) = match &event {
        DaemonQaReportEvent::Started { job_id, generation }
        | DaemonQaReportEvent::Completed {
            job_id, generation, ..
        }
        | DaemonQaReportEvent::Failed {
            job_id, generation, ..
        }
        | DaemonQaReportEvent::Cancelled { job_id, generation } => (*job_id, *generation),
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| format!("QA report scan {generation}"));
    let job_changed =
        |label, lifecycle, exit_code| job_event(job_id, JobKind::Qa, label, lifecycle, exit_code);
    let mapped = match event {
        DaemonQaReportEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonQaReportEvent::Completed {
            reports,
            limitations,
            ..
        } => {
            journal.publish(DaemonEvent::QaSnapshot(
                yoctui_protocol::daemon::DaemonQaSnapshot {
                    generation,
                    capability: "reports".into(),
                    task_bindings: Vec::new(),
                    reports,
                    limitations,
                },
            ))?;
            job_changed(label, LifecycleState::Exited, Some(0))
        }
        DaemonQaReportEvent::Failed { message, .. } => job_changed(
            format!("{label}: {message}"),
            LifecycleState::Failed,
            Some(1),
        ),
        DaemonQaReportEvent::Cancelled { .. } => {
            job_changed(label, LifecycleState::Cancelled, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
