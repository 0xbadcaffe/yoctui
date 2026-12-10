//! User-requested I/O that must not hold the interactive event loop.
use super::*;
use std::future::Future;
use yoctui_model::OperationOutcome;

mod source_editor;

pub(super) const WRITE_CONFIGURATION: &str = "Write build configuration";
const CLIPBOARD_READ: &str = "Read clipboard";

#[derive(Clone, Copy)]
pub(super) enum ClipboardTarget {
    FocusedText,
    EditorPreference,
    #[cfg(unix)]
    DaemonPath,
    WorkbenchTerminal(Option<u64>),
}

impl ClipboardTarget {
    fn accepts(self, app: &App) -> bool {
        if app.operation_display.list_open
            || app.menu.is_open()
            || app.command_palette_open && !matches!(self, Self::FocusedText)
            || app.onboarding.open
        {
            return false;
        }
        match self {
            Self::FocusedText => yoctui_app::text_paste_active(app),
            Self::EditorPreference => app.editor_settings.draft.is_some(),
            #[cfg(unix)]
            Self::DaemonPath => app.screen == Screen::Daemons && app.daemon_manager.editing,
            Self::WorkbenchTerminal(id) => {
                app.screen == Screen::Workbench
                    && app.workbench.current().is_some_and(|session| {
                        session.terminal == id
                            && session.focus == yoctui_model::WorkbenchFocus::Terminal
                    })
                    && !yoctui_app::workbench_modal_open(app)
            }
        }
    }

    fn paste(self, runtime: &mut InteractiveRuntime, text: String) {
        match self {
            Self::FocusedText => {
                let _ =
                    runtime.insert_text_paste(text, yoctui_model::TextAreaPasteSource::Clipboard);
            }
            Self::EditorPreference => runtime.editor_preferences_paste(&text),
            #[cfg(unix)]
            Self::DaemonPath => super::daemon_workspace::append_configuration_paste(
                &mut runtime.app.daemon_manager,
                &text,
            ),
            Self::WorkbenchTerminal(_) => {
                let _ = update(&mut runtime.app, Action::TerminalStagePaste(text));
            }
        }
    }
}

pub(super) type Apply = Box<dyn FnOnce(&mut InteractiveRuntime) + Send>;
pub(super) type Completion = (OperationOutcome, Option<Apply>);

#[derive(Default)]
pub(super) struct CommandIo {
    next_id: u64,
    pub(super) input_generation: u64,
    pub(super) active: Vec<Command>,
    deferred: Vec<Deferred>,
}

pub(super) struct Command {
    pub(super) id: u64,
    input_generation: u64,
    clipboard_target: Option<ClipboardTarget>,
    pub(super) label: &'static str,
    pub(super) screen: Screen,
    on_return: bool,
    build_dir: Option<PathBuf>,
    task: tokio::task::JoinHandle<Completion>,
}

struct Deferred {
    label: &'static str,
    screen: Screen,
    build_dir: Option<PathBuf>,
    apply: Apply,
}

impl InteractiveRuntime {
    pub(super) fn start_command_io(
        &mut self,
        label: &'static str,
        on_return: bool,
        task: impl Future<Output = Completion> + Send + 'static,
    ) -> bool {
        let io = &mut self.command_io;
        if io.active.iter().any(|job| job.label == label) {
            return false;
        }
        io.deferred.retain(|result| result.label != label);
        io.next_id = io.next_id.wrapping_add(1);
        io.active.push(Command {
            id: io.next_id,
            input_generation: io.input_generation,
            clipboard_target: None,
            label,
            screen: self.app.screen,
            on_return,
            build_dir: self.app.workspace.build_dir.clone(),
            task: tokio::spawn(task),
        });
        true
    }

    pub(super) fn view_generated_dts(
        &mut self,
        component: yoctui_model::PlatformComponent,
        path: PathBuf,
    ) {
        use yoctui_model::PlatformComponent::*;
        let screen = match component {
            Kernel => Screen::Kernel,
            BootFirmware | UBoot | BiosUefi => Screen::Firmware,
            Images => Screen::Images,
        };
        let label = "Open generated DTS";
        self.command_io
            .deferred
            .retain(|result| result.label != label);
        self.command_io.deferred.push(Deferred {
            label,
            screen,
            build_dir: self.app.workspace.build_dir.clone(),
            apply: Box::new(move |runtime| {
                if let Some(path) = prepare_single_workspace_file(
                    &mut runtime.app,
                    format!("{} decompiled DTS", component.label()),
                    path,
                ) {
                    runtime.load_source_file(path, false);
                }
            }),
        });
        self.operations
            .notice("Decompile device tree".into(), OperationOutcome::Succeeded);
    }

    pub(super) async fn poll_command_io(&mut self) {
        let finished: Vec<_> = self
            .command_io
            .active
            .extract_if(.., |job| job.task.is_finished())
            .collect();
        for job in finished {
            let (outcome, apply) = job
                .task
                .await
                .unwrap_or_else(|error| (OperationOutcome::Failed(error.to_string()), None));
            if let Some(target) = job.clipboard_target
                && (job.input_generation != self.command_io.input_generation
                    || job.screen != self.app.screen
                    || !target.accepts(&self.app))
            {
                self.operations
                    .notice(job.label.into(), OperationOutcome::Cancelled);
                continue;
            }
            self.operations.notice(job.label.into(), outcome);
            if let Some(apply) = apply {
                if !job.on_return {
                    apply(self);
                    self.render_scheduler.invalidate(RenderCause::State);
                    continue;
                }
                self.command_io.deferred.push(Deferred {
                    label: job.label,
                    screen: job.screen,
                    build_dir: job.build_dir,
                    apply,
                });
            }
        }
        let build_dir = self.app.workspace.build_dir.as_ref();
        self.command_io
            .deferred
            .retain(|job| job.build_dir.as_ref() == build_dir);
        if self.app.active_dialog().is_none()
            && !self.app.menu.is_open()
            && !self.app.command_palette_open
            && !self.app.onboarding.open
            && let Some(index) = self
                .command_io
                .deferred
                .iter()
                .position(|job| job.screen == self.app.screen)
        {
            let result = self.command_io.deferred.remove(index);
            (result.apply)(self);
            self.render_scheduler.invalidate(RenderCause::State);
        }
    }

    pub(super) fn read_clipboard(&mut self, target: ClipboardTarget) {
        if !target.accepts(&self.app)
            || (self.source_editor_loading()
                && matches!(self.app.active_dialog(), Some(Dialog::RecipeEditor(_))))
        {
            return;
        }
        self.command_io.active.retain(|job| {
            if job.label == CLIPBOARD_READ {
                job.task.abort();
                return false;
            }
            true
        });
        self.start_command_io(CLIPBOARD_READ, false, async move {
            let result = crate::clipboard::read_system_clipboard().await;
            let outcome = outcome(&result);
            let apply = result
                .ok()
                .map(|text| -> Apply { Box::new(move |runtime| target.paste(runtime, text)) });
            (outcome, apply)
        });
        if let Some(job) = self.command_io.active.last_mut() {
            job.clipboard_target = Some(target);
        }
    }

    pub(super) fn copy_content(&mut self, content: String) {
        self.start_command_io("Copy to clipboard", false, async move {
            let outcome = match crate::external_editor::write_clipboard(content).await {
                Ok(()) => OperationOutcome::Succeeded,
                Err(message) => OperationOutcome::Failed(message),
            };
            (outcome, None)
        });
    }
}

pub(super) fn outcome<T, E: std::fmt::Display>(
    result: &std::result::Result<T, E>,
) -> OperationOutcome {
    match result {
        Ok(_) => OperationOutcome::Succeeded,
        Err(error) => OperationOutcome::Failed(error.to_string()),
    }
}

pub(super) fn apply_action(action: Action) -> Apply {
    Box::new(move |runtime| {
        let _ = update(&mut runtime.app, action);
    })
}

impl InteractiveRuntime {
    pub(super) fn open_image_artifact(&mut self, root: PathBuf, path: PathBuf) {
        self.start_command_io("Read image artifact", true, async move {
            let result =
                crate::image_artifact_view::read_image_artifact(root.clone(), path.clone()).await;
            let outcome = outcome(&result);
            let apply = result
                .is_ok()
                .then(|| apply_action(Action::ImageArtifactViewed { root, path, result }));
            (outcome, apply)
        });
    }

    pub(super) fn open_task_log(&mut self, path: PathBuf) {
        let requested = path.clone();
        if !self.start_command_io("Read task log", false, async move {
            let result = crate::error_log::read_error_log(path.clone()).await;
            let outcome = outcome(&result);
            let action = match result {
                Ok(content) => Action::ErrorLogLoaded { path, content },
                Err(message) => Action::ErrorLogLoadFailed { path, message },
            };
            (outcome, Some(apply_action(action)))
        }) {
            let _ = update(
                &mut self.app,
                Action::ErrorLogLoadFailed {
                    path: requested,
                    message: "Another task log is loading. Open this log again when it finishes."
                        .into(),
                },
            );
        }
    }
}
