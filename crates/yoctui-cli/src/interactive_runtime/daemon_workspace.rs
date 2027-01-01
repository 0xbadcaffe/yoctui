use super::*;
use yoctui_model::{DaemonControl, DaemonManagerState, OperationOutcome};

#[derive(Default)]
pub(super) struct DaemonManagerIo {
    task: Option<tokio::task::JoinHandle<(DaemonManagerState, OperationOutcome)>>,
    pub(super) explicit_operation: Option<&'static str>,
    next_refresh: Option<Instant>,
}

impl DaemonManagerIo {
    fn refresh(&mut self, app: &mut App, action: Option<DaemonControl>, explicit: bool) {
        if self.task.is_some() {
            if explicit && action.is_none() && self.explicit_operation.is_none() {
                self.explicit_operation = Some("Inspect daemon health");
            }
            return;
        }
        self.explicit_operation = explicit.then_some(match action {
            None => "Inspect daemon health",
            Some(DaemonControl::Start) => "Start daemon",
            Some(DaemonControl::Stop) => "Stop daemon",
            Some(DaemonControl::Restart) => "Restart daemon",
            Some(DaemonControl::Configure) => "Update daemon configuration",
        });
        app.daemon_manager.loading = true;
        app.daemon_manager.message = Some("Refreshing daemon health…".into());
        let build = app.daemon_manager.build_directory.clone();
        let source = app.daemon_manager.source_directory.clone();
        self.task = Some(tokio::spawn(async move {
            let result = if let Some(action) = action {
                Some(crate::daemon_manager_io::control(action, build, source).await)
            } else {
                None
            };
            let mut state = crate::daemon_manager_io::inspect().await;
            let outcome = match result {
                Some(Ok(message)) => {
                    state.message = Some(message);
                    OperationOutcome::Succeeded
                }
                Some(Err(error)) => {
                    state.message = Some(format!("Control refused/failed: {error}"));
                    OperationOutcome::Failed(error.to_string())
                }
                None => OperationOutcome::Succeeded,
            };
            (state, outcome)
        }));
    }

    pub(super) async fn poll(
        &mut self,
        app: &mut App,
        operations: &mut operation_center::OperationCenter,
    ) -> bool {
        let mut changed = false;
        if self.task.as_ref().is_some_and(|task| task.is_finished()) {
            let result = self.task.take().expect("checked task").await;
            let label = self.explicit_operation.take();
            match result {
                Ok((mut state, outcome)) => {
                    if let Some(label) = label {
                        operations.notice(label.into(), outcome);
                    }
                    let current = &app.daemon_manager;
                    state.logs_visible = current.logs_visible;
                    state.scroll = current.scroll;
                    state.visible_rows = current.visible_rows;
                    state.editing = current.editing;
                    state.review = current.review;
                    state.source_field = current.source_field;
                    state.source_directory = if current.editing || current.review.is_some() {
                        current.source_directory.clone()
                    } else {
                        app.workspace
                            .source_dir
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| current.source_directory.clone())
                    };
                    state.build_directory = if current.editing || current.review.is_some() {
                        current.build_directory.clone()
                    } else {
                        app.workspace
                            .build_dir
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| current.build_directory.clone())
                    };
                    if state.message.is_none() {
                        state.message = current
                            .message
                            .clone()
                            .filter(|message| !message.starts_with("Refreshing"));
                    }
                    app.daemon_manager = state;
                }
                Err(error) => {
                    if let Some(label) = label {
                        operations
                            .notice(label.into(), OperationOutcome::Failed(error.to_string()));
                    }
                    app.daemon_manager.loading = false;
                    app.daemon_manager.message = Some(format!("Daemon inspection failed: {error}"));
                }
            }
            self.next_refresh = Some(Instant::now() + Duration::from_secs(5));
            changed = true;
        }
        if app.screen == Screen::Daemons
            && self.task.is_none()
            && self
                .next_refresh
                .is_none_or(|deadline| Instant::now() >= deadline)
            && !app.daemon_manager.editing
            && app.daemon_manager.review.is_none()
        {
            self.refresh(app, None, false);
            changed = true;
        }
        changed
    }

    pub(super) fn abort(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl InteractiveRuntime {
    pub(super) async fn daemon_workspace_key(&mut self, input: Input) -> Result<bool> {
        if self.app.screen != Screen::Daemons
            || self.app.menu.is_open()
            || self.app.command_palette_open
            || self.app.active_dialog().is_some()
            || self.app.onboarding.open
            || (self.app.focus != yoctui_model::FocusTarget::Workspace
                && !self.app.daemon_manager.editing
                && self.app.daemon_manager.review.is_none())
        {
            return Ok(false);
        }
        if !self.app.daemon_manager.editing && self.app.daemon_manager.review.is_none() {
            let delta = match input {
                Input::Down | Input::Char('j') => Some(1),
                Input::Up | Input::Char('k') => Some(-1),
                Input::PageDown => Some(10),
                Input::PageUp => Some(-10),
                Input::Home => Some(isize::MIN),
                Input::End => Some(isize::MAX),
                _ => None,
            };
            if let Some(delta) = delta {
                self.app.scroll_daemon_manager(delta);
                return Ok(true);
            }
        }
        let state = &mut self.app.daemon_manager;
        if state.editing {
            match input {
                Input::Char(c)
                    if !c.is_control() && state.edited_path().len() + c.len_utf8() <= 4096 =>
                {
                    state.edited_path().push(c)
                }
                Input::Backspace => {
                    state.edited_path().pop();
                }
                Input::CtrlU => state.edited_path().clear(),
                Input::Tab | Input::BackTab => state.source_field = !state.source_field,
                Input::CtrlC => {
                    let content = state.edited_path().clone();
                    self.copy_content(content);
                }
                Input::CtrlV => self.read_clipboard(command_io::ClipboardTarget::DaemonPath),
                Input::Enter => {
                    state.editing = false;
                    state.review = Some(DaemonControl::Configure);
                }
                Input::Esc => state.editing = false,
                _ => {}
            }
            return Ok(true);
        }
        if let Some(action) = state.review {
            match input {
                Input::Enter if !state.loading => {
                    state.review = None;
                    self.daemon_manager_io
                        .refresh(&mut self.app, Some(action), true);
                }
                Input::Esc => state.review = None,
                _ => {}
            }
            return Ok(true);
        }
        match input {
            Input::Left if !state.logs_visible => return Ok(false),
            Input::Char('1') | Input::Left => {
                state.logs_visible = false;
                state.scroll = 0;
            }
            Input::Char('2') => {
                state.logs_visible = true;
                state.scroll = 0;
            }
            Input::Char('r') => self.daemon_manager_io.refresh(&mut self.app, None, true),
            Input::Char('c') if !state.loading => {
                state.editing = true;
                state.source_field = false;
                if state.source_directory.is_empty() {
                    state.source_directory = self
                        .app
                        .workspace
                        .source_dir
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                }
                if state.build_directory.is_empty() {
                    state.build_directory = self.session_build_dir.display().to_string();
                }
            }
            Input::Char('s') if !state.loading => state.review = Some(DaemonControl::Start),
            Input::Char('x') if !state.loading => state.review = Some(DaemonControl::Stop),
            Input::Char('t') if !state.loading => state.review = Some(DaemonControl::Restart),
            _ => return Ok(false),
        }
        Ok(true)
    }
}

pub(super) fn append_configuration_paste(state: &mut DaemonManagerState, text: &str) {
    let path = state.edited_path();
    if text.chars().any(char::is_control) || path.len().saturating_add(text.len()) > 4096 {
        state.message = Some("Paste a single-line directory path up to 4096 bytes.".into());
    } else {
        path.push_str(text);
    }
}
