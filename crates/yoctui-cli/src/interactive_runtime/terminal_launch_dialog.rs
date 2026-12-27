//! Keep the existing chooser routes separate from the other editor dialogs.
use super::*;

impl InteractiveRuntime {
    fn inspection_pending(&self) -> bool {
        self.recipe_inspection_operation.is_some()
            || self.platform_inspection_operation.is_some()
            || self.configuration_io.active()
    }

    pub(super) async fn poll_menuconfig_confirmation(&mut self) -> Result<bool> {
        if self.app.terminal.waiting_menuconfig.is_none() {
            return Ok(false);
        }
        let busy = self.inspection_pending();
        if resume_confirmation(&mut self.app, self.daemon_attached, busy) {
            self.route_terminal_launch_dialog(Input::Enter).await?;
        }
        Ok(self.app.terminal.waiting_menuconfig.is_none())
    }

    pub(super) async fn route_terminal_launch_dialog(
        &mut self,
        input: Input,
    ) -> Result<KeyRouteOutcome> {
        let runtime = self;
        let workbench = (runtime.app.screen == Screen::Workbench)
            .then_some(runtime.app.workbench.active)
            .flatten();
        if runtime.app.terminal.waiting_menuconfig.is_some() {
            if input != Input::Esc {
                return Ok(KeyRouteOutcome::Handled);
            }
            runtime.app.terminal.waiting_menuconfig = None;
        }
        let busy = runtime.inspection_pending();
        if native_metadata_scope::hold_pending_inspection_launch(
            &mut runtime.app,
            runtime.daemon_attached,
            busy,
            input,
        ) {
            return Ok(KeyRouteOutcome::Handled);
        }
        let effect = terminal_launch_dialog_action(input)
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        match effect {
            Some(effect @ Effect::Terminal(_)) => {
                if let (
                    Some(id),
                    Effect::Terminal(yoctui_model::TerminalEffect::Create { name, .. }),
                ) = (workbench, &effect)
                {
                    runtime.pending_workbench_terminal = Some((
                        id,
                        name.clone(),
                        runtime
                            .app
                            .daemon
                            .pty_sessions
                            .iter()
                            .map(|s| s.id)
                            .max()
                            .unwrap_or(0),
                        runtime.app.daemon.instance_id,
                        Instant::now(),
                    ));
                    runtime.app.screen = Screen::Workbench;
                    if let Some(session) = runtime.app.workbench.current_mut() {
                        session.focus = yoctui_model::WorkbenchFocus::Terminal;
                        session.output = yoctui_model::WorkbenchOutput::Terminal;
                    }
                }
                let routed =
                    submit_daemon_effect(&mut runtime.daemon_runtime, &mut runtime.app, &effect);
                if routed == Some(false) {
                    runtime.app.cancel_pending_platform_menuconfig();
                } else if routed.is_none() {
                    if let Effect::Terminal(yoctui_model::TerminalEffect::Create {
                        kind: yoctui_model::TerminalCreationKind::GitUi,
                        program,
                        cwd,
                        arguments,
                        ..
                    }) = effect
                    {
                        if let Err(error) = runtime.guard.suspend() {
                            runtime.app.notification = Some(format!("Cannot open GitUI: {error}"));
                        } else {
                            let result = tokio::task::spawn_blocking(move || {
                                std::process::Command::new(program)
                                    .args(arguments)
                                    .current_dir(cwd)
                                    .status()
                            })
                            .await;
                            let restored = runtime.guard.resume();
                            runtime.app.notification = Some(match (result, restored) {
                                (_, Err(error)) => format!("Cannot restore terminal: {error}"),
                                (Ok(Ok(status)), Ok(())) if status.success() => {
                                    "GitUI closed; source status will refresh.".into()
                                }
                                (result, _) => format!("GitUI finished: {result:?}"),
                            });
                        }
                    } else {
                        runtime.app.cancel_pending_platform_menuconfig();
                        runtime.app.notification = Some("Embedded terminal unavailable: connect to the daemon or choose a detached terminal.".into());
                    }
                }
            }
            Some(Effect::LaunchDetachedTerminal(request)) => {
                begin_detached_terminal_launch(
                    &mut runtime.app,
                    &mut runtime.detached_terminal_operation,
                    request,
                );
            }
            _ => {}
        }
        Ok(KeyRouteOutcome::Handled)
    }
}

// Never replay a confirmation against a new workspace, request or daemon.
pub(super) fn resume_confirmation(app: &mut App, attached: bool, busy: bool) -> bool {
    let Some((instance, approved)) = &app.terminal.waiting_menuconfig else {
        return false;
    };
    let valid = attached
        && app.daemon.instance_id == Some(*instance)
        && app.daemon.status == yoctui_model::ClientReplicaStatus::Current
        && app.workspace.build_dir.as_ref() == Some(&approved.request.cwd)
        && !app.platform_menuconfig_busy()
        && matches!(app.active_dialog(), Some(Dialog::TerminalLaunch(current)) if current == approved);
    if valid && busy {
        return false;
    }
    app.terminal.waiting_menuconfig = None;
    if !valid {
        app.notification = Some("Menuconfig launch cancelled because the session changed.".into());
    }
    valid
}
