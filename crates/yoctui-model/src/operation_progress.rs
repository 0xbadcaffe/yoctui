use crate::Screen;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationProgress {
    pub label: String,
    pub screen: Screen,
    pub stage: &'static str,
    pub units: Option<(u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationOutcome {
    Succeeded,
    Partial(String),
    Failed(String),
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationNotice {
    pub label: String,
    pub outcome: OperationOutcome,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OperationDisplay {
    pub active: Vec<OperationProgress>,
    pub notice: Option<OperationNotice>,
    pub recent: std::collections::VecDeque<OperationNotice>,
    pub list_open: bool,
    pub scroll: usize,
}

impl OperationDisplay {
    pub fn foreground(&self, screen: Screen) -> Option<&OperationProgress> {
        self.active
            .iter()
            .find(|operation| operation.screen == screen)
            .or_else(|| self.active.first())
    }
}
