//! Daemon publish security.
use super::*;
#[cfg(unix)]
use crate::daemon_publish_job::{job_event, job_output_event};

#[cfg(unix)]
pub(crate) fn publish_daemon_security_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_security::DaemonSecurityEvent,
) -> Result<()> {
    use daemon_security::DaemonSecurityEvent;
    use yoctui_protocol::daemon::{DaemonEvent, JobKind, LifecycleState};
    let (job_id, generation) = match &event {
        DaemonSecurityEvent::Started { job_id, generation }
        | DaemonSecurityEvent::Completed {
            job_id, generation, ..
        }
        | DaemonSecurityEvent::Failed {
            job_id, generation, ..
        }
        | DaemonSecurityEvent::Cancelled { job_id, generation } => (*job_id, *generation),
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| format!("Security report scan {generation}"));
    let job_changed = |label, lifecycle, exit_code| {
        job_event(job_id, JobKind::Security, label, lifecycle, exit_code)
    };
    let mapped = match event {
        DaemonSecurityEvent::Started { .. } => job_changed(label, LifecycleState::Running, None),
        DaemonSecurityEvent::Completed {
            reports,
            limitations,
            ..
        } => {
            journal.publish(DaemonEvent::SecuritySnapshot(
                yoctui_protocol::daemon::DaemonSecuritySnapshot {
                    generation,
                    reports,
                    limitations,
                },
            ))?;
            job_changed(label, LifecycleState::Exited, Some(0))
        }
        DaemonSecurityEvent::Failed { message, .. } => job_changed(
            format!("{label}: {message}"),
            LifecycleState::Failed,
            Some(1),
        ),
        DaemonSecurityEvent::Cancelled { .. } => {
            job_changed(label, LifecycleState::Cancelled, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}

#[cfg(unix)]
pub(crate) fn publish_daemon_security_mapper_event(
    journal: &mut yoctui_protocol::daemon::DaemonSnapshotJournal,
    event: daemon_security::DaemonSecurityMapperEvent,
) -> Result<()> {
    use daemon_security::DaemonSecurityMapperEvent;
    use yoctui_protocol::daemon::{JobKind, LifecycleState};
    let job_id = match &event {
        DaemonSecurityMapperEvent::Started { job_id, .. }
        | DaemonSecurityMapperEvent::Output { job_id, .. }
        | DaemonSecurityMapperEvent::Completed { job_id, .. }
        | DaemonSecurityMapperEvent::Failed { job_id, .. }
        | DaemonSecurityMapperEvent::Cancelled { job_id, .. }
        | DaemonSecurityMapperEvent::Lost { job_id, .. } => *job_id,
    };
    let label = journal
        .snapshot()
        .jobs
        .iter()
        .find(|job| job.id == job_id)
        .map(|job| job.label.clone())
        .unwrap_or_else(|| "Security package map".into());
    let job_changed = |label, lifecycle, exit_code| {
        job_event(job_id, JobKind::Security, label, lifecycle, exit_code)
    };
    let mapped = match event {
        DaemonSecurityMapperEvent::Started { .. } => {
            job_changed(label, LifecycleState::Running, None)
        }
        DaemonSecurityMapperEvent::Output {
            stream,
            line,
            truncated,
            ..
        } => job_output_event(
            format!("security-map:{stream:?}"),
            matches!(stream, yoctui_model::SecurityOutputStream::Stderr),
            line,
            truncated,
        ),
        DaemonSecurityMapperEvent::Completed { exit_code, .. } => {
            job_changed(label, LifecycleState::Exited, exit_code)
        }
        DaemonSecurityMapperEvent::Failed { exit_code, .. } => {
            job_changed(label, LifecycleState::Failed, exit_code)
        }
        DaemonSecurityMapperEvent::Cancelled { exit_code, .. } => {
            job_changed(label, LifecycleState::Cancelled, exit_code)
        }
        DaemonSecurityMapperEvent::Lost { message, .. } => {
            job_changed(format!("{label}: {message}"), LifecycleState::Lost, None)
        }
    };
    journal.publish(mapped)?;
    Ok(())
}
