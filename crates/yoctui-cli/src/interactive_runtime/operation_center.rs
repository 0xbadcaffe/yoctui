use super::*;
use std::collections::{BTreeMap, VecDeque};
use yoctui_model::{OperationNotice, OperationOutcome, OperationProgress};

mod observations;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Workspace(&'static str),
    Daemon(u64),
    Job(u64),
    Terminal(u64),
    Command(u64),
    RecipeInspection,
    Maintenance(u64),
}

#[derive(Clone, Copy)]
enum State<'a> {
    Idle,
    Active {
        stage: &'static str,
        units: Option<(u64, u64)>,
    },
    Succeeded,
    Partial(&'a str),
    Failed(&'a str),
    Cancelled,
}

impl State<'_> {
    const RUNNING: Self = Self::Active {
        stage: "Working",
        units: None,
    };
}

#[derive(Default)]
pub(super) struct OperationCenter {
    active: BTreeMap<Key, OperationProgress>,
    next_active: BTreeMap<Key, OperationProgress>,
    notices: VecDeque<OperationNotice>,
    recent: VecDeque<OperationNotice>,
    recent_changed: bool,
    visible_until: Option<Instant>,
    daemon_instance: Option<yoctui_model::DaemonModelInstanceId>,
    daemon_revision: Option<(u64, u64)>,
    known_remote: std::collections::BTreeSet<Key>,
}

impl OperationCenter {
    fn observe(
        &mut self,
        key: Key,
        label: &str,
        screen: Screen,
        state: State<'_>,
        announce_new: bool,
    ) {
        if let State::Active { stage, units } = state {
            let mut progress = self
                .active
                .remove(&key)
                .unwrap_or_else(|| OperationProgress {
                    label: label.into(),
                    screen,
                    stage,
                    units,
                });
            progress.stage = stage;
            progress.units = units.filter(|(done, total)| *total > 0 && done <= total);
            self.next_active.insert(key, progress);
            return;
        }
        let previous = self.active.remove(&key);
        if (!announce_new && previous.is_none()) || matches!(state, State::Idle) {
            return;
        }
        let outcome = match state {
            State::Succeeded => OperationOutcome::Succeeded,
            State::Partial(detail) => OperationOutcome::Partial(detail.into()),
            State::Failed(detail) => OperationOutcome::Failed(detail.into()),
            State::Cancelled => OperationOutcome::Cancelled,
            _ => return,
        };
        self.notice(label.into(), outcome);
    }

    pub(super) fn notice(&mut self, label: String, outcome: OperationOutcome) {
        const MAX_NOTICES: usize = 32;
        if self.notices.len() == MAX_NOTICES {
            self.notices.pop_front();
        }
        const RETAINED_RESULTS: usize = 24;
        if self.recent.len() == RETAINED_RESULTS {
            self.recent.pop_back();
        }
        let notice = OperationNotice { label, outcome };
        self.recent.push_front(notice.clone());
        self.notices.push_back(notice);
        self.recent_changed = true;
    }

    fn update_view(&mut self, app: &mut App, now: Instant) -> bool {
        // A missing observation (for example a detached daemon or a superseded
        // search) never turns into a successful completion.
        std::mem::swap(&mut self.active, &mut self.next_active);
        self.next_active.clear();
        let count = self.active.len();
        let mut changed = app.operation_display.active.len() != count
            || !app.operation_display.active.iter().eq(self.active.values());
        if changed {
            app.operation_display.active = self.active.values().cloned().collect();
        }
        if std::mem::take(&mut self.recent_changed) {
            app.operation_display.recent.clone_from(&self.recent);
            changed = true;
        }
        let can_show = matches!(app.active_dialog(), None | Some(Dialog::RecipeEditor(_)))
            && !app.menu.is_open()
            && !app.onboarding.open
            && !app.command_palette_open
            && !app.keymap_preferences_ui.open
            && !app.operation_display.list_open
            && !app
                .notification
                .as_deref()
                .is_some_and(yoctui_model::notification_requires_acknowledgement);
        if !can_show && self.visible_until.is_some() {
            self.visible_until = Some(now + Duration::from_secs(6));
        }
        if self.visible_until.is_some_and(|deadline| now >= deadline) {
            self.visible_until = None;
            app.operation_display.notice = None;
            changed = true;
        }
        if self.visible_until.is_none()
            && can_show
            && let Some(notice) = self.notices.pop_front()
        {
            self.visible_until = Some(now + Duration::from_secs(6));
            app.operation_display.notice = Some(notice);
            changed = true;
        }
        changed
    }
}

impl InteractiveRuntime {
    pub(super) fn refresh_operation_progress(&mut self) {
        self.operations.observe_workspaces(&self.app);
        self.operations.observe_jobs(&self.app);
        if let Some((label, screen)) = self.inspection_progress()
            && screen != Screen::Dependencies
        {
            self.operations
                .observe(Key::RecipeInspection, label, screen, State::RUNNING, false);
        }
        #[cfg(unix)]
        if let Some(label) = self.daemon_manager_io.explicit_operation {
            self.operations.observe(
                Key::Workspace(label),
                label,
                Screen::Daemons,
                State::RUNNING,
                false,
            );
        }
        for (active, label, screen) in [
            (
                self.clone_operation.is_some(),
                "Clone Poky",
                Screen::BuildEnvironment,
            ),
            (
                self.devtool_status_operation.is_some(),
                "Inspect Devtool status",
                Screen::Devtool,
            ),
            (
                self.detached_terminal_operation.is_some(),
                "Start detached terminal",
                Screen::TerminalSessions,
            ),
        ] {
            if active {
                self.operations.observe(
                    Key::Workspace(label),
                    label,
                    screen,
                    State::RUNNING,
                    false,
                );
            }
        }
        for job in &self.command_io.active {
            self.operations.observe(
                Key::Command(job.id),
                job.label,
                job.screen,
                State::RUNNING,
                false,
            );
        }
        if self.operations.update_view(&mut self.app, Instant::now()) {
            self.render_scheduler.invalidate(RenderCause::State);
        }
    }
}

impl InteractiveRuntime {
    pub(super) fn route_operation_list(&mut self, input: Input, key: event::KeyEvent) -> bool {
        let app = &mut self.app;
        if !app.operation_display.list_open {
            if input != Input::F10
                || app.active_dialog().is_some()
                || app.menu.is_open()
                || app.command_palette_open
                || app.onboarding.open
                || app.keymap_preferences_ui.open
                || app.editor_settings.draft.is_some()
                || app.terminal.mode == yoctui_model::TerminalWorkbenchMode::KillConfirmation
                || (app.screen == Screen::Daemons
                    && (app.daemon_manager.editing || app.daemon_manager.review.is_some()))
                || (app.screen == Screen::Workbench && yoctui_app::workbench_modal_open(app))
                || yoctui_app::text_paste_active(app)
                || app.platform_menuconfig_visible()
                || terminal_workspace::terminal_writer_key_effect(app, key).is_some()
            {
                return false;
            }
            app.operation_display.list_open = true;
            app.operation_display.scroll = 0;
            return true;
        }
        match input {
            Input::Esc | Input::F10 => app.operation_display.list_open = false,
            Input::Up | Input::Char('k') => self.scroll_operation_list(-1),
            Input::Down | Input::Char('j') => self.scroll_operation_list(1),
            Input::PageUp => self.scroll_operation_list(-8),
            Input::PageDown => self.scroll_operation_list(8),
            Input::Home => app.operation_display.scroll = 0,
            Input::End => self.scroll_operation_list(isize::MAX),
            _ => {}
        }
        true
    }

    pub(super) fn scroll_operation_list(&mut self, delta: isize) {
        let display = &mut self.app.operation_display;
        let visible = self
            .terminal
            .size()
            .map_or(8, |size| usize::from(size.height.saturating_sub(8)))
            .max(1);
        let max = (display.active.len() + display.recent.len()).saturating_sub(visible);
        display.scroll = display.scroll.saturating_add_signed(delta).min(max);
    }
}

#[cfg(test)]
#[path = "../tests/interactive_runtime/operation_center.rs"]
mod tests;
