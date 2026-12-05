//! Shared events for background jobs without progress counters.

use yoctui_protocol::daemon::{
    DaemonEvent, JobId, JobKind, JobSummary, LifecycleState, LogRecord, LogSeverity,
};

pub(crate) fn job_event(
    id: JobId,
    kind: JobKind,
    label: String,
    lifecycle: LifecycleState,
    exit_code: Option<i32>,
) -> DaemonEvent {
    DaemonEvent::JobChanged(JobSummary {
        id,
        kind,
        label,
        lifecycle,
        progress_current: None,
        progress_total: None,
        exit_code,
    })
}

pub(crate) fn job_output_event(
    source: String,
    stderr: bool,
    mut line: String,
    truncated: bool,
) -> DaemonEvent {
    if truncated {
        line.push_str(" [truncated]");
    }
    DaemonEvent::Log(LogRecord {
        source,
        severity: if stderr {
            LogSeverity::Warning
        } else {
            LogSeverity::Info
        },
        message: line,
        unix_ms: super::unix_ms(),
        recipe: None,
        task: None,
        path: None,
        build: None,
    })
}
