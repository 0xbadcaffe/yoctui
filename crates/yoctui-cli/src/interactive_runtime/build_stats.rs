//! Keep filesystem traversal off the TUI thread. A replaced workspace never
//! adopts a result that came from its predecessor.
use super::*;

type Worker = tokio::task::JoinHandle<Result<yoctui_model::BuildStatsReport, String>>;
#[derive(Default)]
pub(super) struct StatsReader {
    current: Option<(PathBuf, u64, Worker)>,
    completed: Option<(PathBuf, u64)>,
    status: Option<yoctui_model::BuildStatus>,
}

impl StatsReader {
    pub(super) async fn poll(&mut self, app: &mut App) -> bool {
        use yoctui_model::BuildStatus::{Cancelled, Completed, Failed, Lost};
        // A newly finished job can have more records than the read that
        // started during the build. Never advance an explicitly chosen run.
        let previous = self.status.replace(app.build.status);
        if previous.is_some_and(|old| old != app.build.status)
            && matches!(app.build.status, Completed | Cancelled | Failed | Lost)
            && app.build_stats.requested.is_none()
        {
            app.build_stats.revision = app.build_stats.revision.wrapping_add(1);
        }
        if self.current.is_none() && app.screen != Screen::Insights {
            return false;
        }
        let state = &mut app.build_stats;
        let Some(build) = app.workspace.build_dir.as_ref() else {
            self.current = None;
            if state.source.is_some() {
                *state = Default::default();
                self.completed = None;
                return true;
            }
            return false;
        };
        let resolve = |key: &str, base: &std::path::Path| {
            app.workspace
                .variables
                .get(key)
                .filter(|v| !v.is_empty() && !v.contains("${"))
                .map(|v| build.join(v))
                .unwrap_or_else(|| base.to_owned())
        };
        let tmp = resolve("TMPDIR", &build.join("tmp"));
        let root = resolve("BUILDSTATS_BASE", &tmp.join("buildstats"));
        if state.source.as_ref() != Some(&root) {
            *state = Default::default();
            state.source = Some(root.clone());
            self.completed = None;
        }
        if let Some((_, _, job)) = &self.current {
            if !job.is_finished() {
                return false;
            }
            let (path, revision, job) = self.current.take().unwrap();
            let result = job.await.unwrap_or_else(|e| Err(e.to_string()));
            if path == root && state.revision == revision {
                state.install(result);
                self.completed = Some((path, revision));
                return true;
            }
        }
        if app.screen != Screen::Insights
            || self
                .completed
                .as_ref()
                .is_some_and(|(path, rev)| path == &root && *rev == state.revision)
        {
            return false;
        }
        let requested = state.requested.clone();
        state.loading = true;
        self.current = Some((
            root.clone(),
            state.revision,
            tokio::task::spawn_blocking(move || {
                yoctui_bitbake::load_buildstats(&root, requested.as_deref())
            }),
        ));
        true
    }
}
