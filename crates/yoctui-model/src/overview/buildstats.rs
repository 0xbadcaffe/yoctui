use std::sync::Arc;

/// Per-task accounting emitted by buildstats.bbclass. Keep absent values
/// distinct from measured zero, especially for setscene and failed tasks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskCost {
    pub recipe: String,
    pub task: String,
    pub elapsed_ms: u64,
    pub started_ms: Option<u64>,
    pub peak_kib: Option<u64>,
    pub io_bytes: Option<u64>,
    pub status: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CostMetric {
    #[default]
    Time,
    PeakMemory,
    DiskIo,
}

impl CostMetric {
    pub fn value(self, row: &TaskCost) -> Option<u64> {
        match self {
            Self::Time => Some(row.elapsed_ms),
            Self::PeakMemory => row.peak_kib,
            Self::DiskIo => row.io_bytes,
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct BuildStatsReport {
    pub runs: Vec<String>,
    pub current: usize,
    pub wall_time_ms: Option<u64>,
    pub tasks: Vec<TaskCost>,
    pub skipped: usize,
    pub truncated: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuildStatsAction {
    Move(isize),
    Run(isize),
    Sort,
    Refresh,
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct BuildStatsState {
    pub source: Option<std::path::PathBuf>,
    pub requested: Option<String>,
    pub report: Option<Arc<BuildStatsReport>>,
    pub error: Option<String>,
    pub loading: bool,
    pub revision: u64,
    pub selection: usize,
    pub metric: CostMetric,
    pub order: Arc<[usize]>,
    pub timeline: Arc<[usize]>,
    pub end_ms: u64,
}

impl BuildStatsState {
    pub fn install(&mut self, result: Result<BuildStatsReport, String>) {
        self.loading = false;
        self.selection = 0;
        match result {
            Err(message) => {
                self.error = Some(message);
                self.report = None;
                self.order = Arc::default();
                self.timeline = Arc::default();
                self.end_ms = 0;
            }
            Ok(report) => {
                self.error = None;
                let tasks = &report.tasks;
                let mut timed: Vec<_> = (0..tasks.len())
                    .filter(|&i| tasks[i].started_ms.is_some())
                    .collect();
                timed.sort_unstable_by_key(|&i| (tasks[i].started_ms, i));
                self.end_ms = timed
                    .iter()
                    .map(|&i| {
                        tasks[i]
                            .started_ms
                            .unwrap_or_default()
                            .saturating_add(tasks[i].elapsed_ms)
                    })
                    .max()
                    .unwrap_or_default();
                self.timeline = timed.into();
                self.report = Some(Arc::new(report));
                self.rank();
            }
        }
    }

    fn rank(&mut self) {
        let Some(report) = self.report.as_ref() else {
            return;
        };
        let mut order = (0..report.tasks.len())
            .filter(|&i| self.metric.value(&report.tasks[i]).is_some())
            .collect::<Vec<_>>();
        order.sort_unstable_by_key(|&i| {
            let row = &report.tasks[i];
            (
                std::cmp::Reverse(self.metric.value(row)),
                &row.recipe,
                &row.task,
            )
        });
        self.order = order.into();
    }

    pub fn apply(&mut self, action: BuildStatsAction) {
        match action {
            BuildStatsAction::Move(delta) => {
                self.selection = self
                    .selection
                    .saturating_add_signed(delta)
                    .min(self.order.len().saturating_sub(1))
            }
            BuildStatsAction::Sort => {
                self.metric = match self.metric {
                    CostMetric::Time => CostMetric::PeakMemory,
                    CostMetric::PeakMemory => CostMetric::DiskIo,
                    CostMetric::DiskIo => CostMetric::Time,
                };
                self.selection = 0;
                self.rank();
            }
            BuildStatsAction::Run(delta) if !self.loading => {
                let Some(report) = &self.report else { return };
                let index = report
                    .current
                    .saturating_add_signed(delta)
                    .min(report.runs.len().saturating_sub(1));
                if index != report.current {
                    self.requested = report.runs.get(index).cloned();
                    self.revision = self.revision.wrapping_add(1);
                }
            }
            BuildStatsAction::Refresh if !self.loading => {
                self.requested = None;
                self.revision = self.revision.wrapping_add(1);
            }
            _ => {}
        }
    }
}
