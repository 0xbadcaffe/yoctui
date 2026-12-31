//! Keep recovery metadata current across a hard stop without syncing every
//! progress event, terminal frame, or client attach to disk.
use super::*;
use yoctui_protocol::{daemon::DaemonSnapshot, daemon_persist::DaemonPersistPaths};

pub(super) struct Checkpoint {
    saved: Option<DaemonPersistedState>,
    writing: Option<tokio::task::JoinHandle<Result<DaemonPersistedState>>>,
    retry_at: Instant,
}

impl Checkpoint {
    pub(super) fn new(saved: DaemonPersistedState) -> Self {
        Self {
            saved: Some(saved),
            writing: None,
            retry_at: Instant::now(),
        }
    }

    pub(super) async fn poll(
        &mut self,
        snapshot: &DaemonSnapshot,
        paths: &DaemonPersistPaths,
        boot_id: &str,
    ) {
        // Coalesce changes while the previous atomic rename/fsync is pending.
        if self
            .writing
            .as_ref()
            .is_some_and(|task| !task.is_finished())
        {
            return;
        }
        self.finish().await;
        if Instant::now() < self.retry_at
            || self
                .saved
                .as_ref()
                .is_some_and(|saved| unchanged(saved, snapshot))
        {
            return;
        }
        let state = DaemonPersistedState::capture(
            snapshot,
            unix_ms(),
            boot_id.to_owned(),
            Vec::new(),
            PersistedPreferences::default(),
        );
        let paths = paths.clone();
        self.writing = Some(tokio::task::spawn_blocking(move || {
            write_persisted_state(&paths, &state)?;
            Ok(state)
        }));
    }

    pub(super) async fn finish(&mut self) {
        if let Some(task) = self.writing.take() {
            match task
                .await
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok(saved) => self.saved = Some(saved),
                Err(error) => {
                    tracing::warn!(%error, "could not save daemon recovery state");
                    self.retry_at = Instant::now() + Duration::from_secs(5);
                }
            }
        }
    }
}

fn unchanged(saved: &DaemonPersistedState, current: &DaemonSnapshot) -> bool {
    saved.last_sequence == current.sequence
        || (saved
            .job_history
            .iter()
            .map(|j| (j.id, j.lifecycle, j.exit_code))
            .eq(current
                .jobs
                .iter()
                .map(|j| (j.id, j.lifecycle, j.exit_code)))
            && saved
                .terminal_sessions
                .iter()
                .map(|p| (p.id, p.previous_lifecycle, p.exit_code))
                .eq(current
                    .pty_sessions
                    .iter()
                    .map(|p| (p.id.0, p.lifecycle, p.exit_code)))
            && saved
                .raw_executions
                .iter()
                .map(|e| (&e.request.request_id, e.phase))
                .eq(current
                    .raw_executions
                    .iter()
                    .map(|e| (&e.request.request_id, e.phase)))
            && saved.raw_history == current.raw_history)
}

#[cfg(test)]
#[path = "../tests/daemon_checkpoint.rs"]
mod tests;
