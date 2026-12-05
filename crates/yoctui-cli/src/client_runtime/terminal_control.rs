#[cfg(test)]
use yoctui_app::PrefixCommand;
#[cfg(test)]
use yoctui_model::ClientDaemonLifecycle;
use yoctui_model::{App, TerminalEffect};
use yoctui_protocol::daemon::{
    ClientLayoutEvent, CommandRequest, DaemonCommand, PaneId, PtyInput, PtyResize, PtySessionId,
    PtyViewport, RequestId, TerminalDimensions,
};

use super::{ClientRuntimeError, InteractiveDaemonRuntime, RuntimeEffectRoute};

impl InteractiveDaemonRuntime {
    pub(super) fn reconcile_terminal_removals(
        &mut self,
        app: &App,
    ) -> Result<(), ClientRuntimeError> {
        if app.daemon.status != yoctui_model::ClientReplicaStatus::Current {
            return Ok(());
        }
        let mut index = 0;
        while index < self.pending_terminal_removals.len() {
            let (instance, id) = self.pending_terminal_removals[index];
            if instance != app.daemon.instance_id {
                self.pending_terminal_removals.remove(index);
                continue;
            }
            match app
                .daemon
                .pty_sessions
                .iter()
                .find(|session| session.id == id)
            {
                Some(session) if !session.lifecycle.is_terminal() => {
                    index += 1;
                }
                Some(_) => {
                    self.route_terminal_effect(app, &TerminalEffect::Close { session_id: id })?;
                    self.pending_terminal_removals.remove(index);
                }
                None => {
                    self.pending_terminal_removals.remove(index);
                }
            }
        }
        Ok(())
    }

    pub fn resize_selected_terminal(
        &mut self,
        app: &App,
        dimensions: yoctui_model::PtyDimensions,
    ) -> Result<bool, ClientRuntimeError> {
        let Some(details) = app.selected_terminal_details() else {
            self.last_pty_resize = None;
            return Ok(false);
        };
        if !app.selected_terminal_is_writer() {
            self.last_pty_resize = None;
            return Ok(false);
        }
        let dimensions = TerminalDimensions {
            columns: dimensions.columns,
            rows: dimensions.rows,
        };
        if details.columns == dimensions.columns && details.rows == dimensions.rows {
            self.last_pty_resize = None;
            return Ok(false);
        }
        let resize_key = (details.id, details.writer_epoch, dimensions);
        if self.last_pty_resize == Some(resize_key) {
            return Ok(false);
        }
        let request_id = RequestId(self.next_request);
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or(ClientRuntimeError::RequestSpaceExhausted)?;
        self.transport.pty_resize(PtyResize {
            request_id,
            session_id: PtySessionId(details.id),
            writer_epoch: details.writer_epoch,
            dimensions,
        })?;
        self.last_pty_resize = Some(resize_key);
        Ok(true)
    }
    pub(super) fn route_terminal_effect(
        &mut self,
        app: &App,
        effect: &TerminalEffect,
    ) -> Result<RuntimeEffectRoute, ClientRuntimeError> {
        let request_id = RequestId(self.next_request);
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or(ClientRuntimeError::RequestSpaceExhausted)?;
        let completion = match effect {
            TerminalEffect::Create {
                name,
                completion: Some(completion),
                ..
            } => Some((name.clone(), completion.clone())),
            _ => None,
        };
        match effect {
            TerminalEffect::Create {
                name,
                kind,
                cwd,
                program,
                arguments,
                ..
            } => {
                let command = embedded_terminal_command(*kind, program, arguments)?;
                self.transport.command(CommandRequest {
                    request_id,
                    expected_generation: None,
                    command: DaemonCommand::CreatePty {
                        name: name.clone(),
                        kind: wire_terminal_kind(*kind),
                        cwd: cwd.display().to_string(),
                        command,
                        dimensions: TerminalDimensions {
                            columns: 120,
                            rows: 40,
                        },
                    },
                })?
            }
            TerminalEffect::TakeControl {
                session_id,
                expected_epoch,
            } => {
                self.transport
                    .pty_layout(ClientLayoutEvent::AttachSession {
                        pane_id: PaneId(app.pane_layout.focused.0),
                        session_id: PtySessionId(*session_id),
                    })?;
                self.transport.command(CommandRequest {
                    request_id,
                    // The session epoch protects this lease. Output and the preceding
                    // attach may advance the unrelated global generation.
                    expected_generation: None,
                    command: DaemonCommand::TakePtyControl {
                        session_id: PtySessionId(*session_id),
                        expected_epoch: *expected_epoch,
                    },
                })?;
            }
            TerminalEffect::ReleaseControl {
                session_id,
                writer_epoch,
            } => self.transport.command(CommandRequest {
                request_id,
                expected_generation: None,
                command: DaemonCommand::ReleasePtyControl {
                    session_id: PtySessionId(*session_id),
                    expected_epoch: *writer_epoch,
                },
            })?,
            TerminalEffect::Input {
                session_id,
                writer_epoch,
                bytes,
            } => self.transport.pty_input(PtyInput {
                request_id,
                session_id: PtySessionId(*session_id),
                writer_epoch: *writer_epoch,
                bytes: bytes.clone(),
            })?,
            TerminalEffect::Viewport {
                session_id,
                scrollback_offset,
            } => {
                self.transport.pty_viewport(PtyViewport {
                    request_id,
                    session_id: PtySessionId(*session_id),
                    scrollback_offset: u32::try_from(*scrollback_offset)
                        .map_err(|_| ClientRuntimeError::InvalidTerminalViewport)?,
                    client_only: true,
                })?;
                self.pending_terminal_viewport = Some(request_id);
            }
            TerminalEffect::Rename { session_id, name } => {
                self.transport.command(CommandRequest {
                    request_id,
                    expected_generation: None,
                    command: DaemonCommand::RenamePty {
                        session_id: PtySessionId(*session_id),
                        name: name.clone(),
                    },
                })?;
            }
            TerminalEffect::Terminate { session_id } => {
                self.transport.command(CommandRequest {
                    request_id,
                    expected_generation: None,
                    command: DaemonCommand::TerminatePty {
                        session_id: PtySessionId(*session_id),
                        force: true,
                        confirmation: None,
                    },
                })?;
                let target = (app.daemon.instance_id, *session_id);
                if !self.pending_terminal_removals.contains(&target)
                    && self.pending_terminal_removals.len() < 16
                {
                    self.pending_terminal_removals.push(target);
                }
            }
            TerminalEffect::Close { session_id } => {
                self.transport.command(CommandRequest {
                    request_id,
                    expected_generation: None,
                    command: DaemonCommand::ClosePty {
                        session_id: PtySessionId(*session_id),
                    },
                })?;
            }
        }
        if let Some((name, completion)) = completion {
            if self.pending_terminal_completions.len() >= 16 {
                self.pending_terminal_completions.remove(0);
            }
            self.pending_terminal_completions
                .push(super::PendingTerminalCompletion {
                    name,
                    known_sessions: app
                        .daemon
                        .pty_sessions
                        .iter()
                        .map(|session| session.id)
                        .collect(),
                    session_id: None,
                    completion,
                });
        }
        Ok(RuntimeEffectRoute::Daemon(request_id))
    }
    pub fn detach_terminal(&mut self, app: &App) -> Result<(), ClientRuntimeError> {
        let session = app
            .selected_terminal_session()
            .ok_or(ClientRuntimeError::MissingPtySession)?;
        self.transport
            .pty_layout(ClientLayoutEvent::DetachSession {
                pane_id: PaneId(app.pane_layout.focused.0),
                session_id: PtySessionId(session.id),
            })?;
        Ok(())
    }
}

pub(super) fn embedded_terminal_command(
    kind: yoctui_model::TerminalCreationKind,
    program: &std::path::Path,
    arguments: &[String],
) -> std::io::Result<yoctui_protocol::daemon::PtyCommand> {
    let (program, arguments) = if matches!(
        kind,
        yoctui_model::TerminalCreationKind::Menuconfig
            | yoctui_model::TerminalCreationKind::Devshell
    ) {
        crate::menuconfig_relay::command(program, arguments)?
    } else {
        (program.to_owned(), arguments.to_owned())
    };
    Ok(yoctui_protocol::daemon::PtyCommand {
        program: program.display().to_string(),
        arguments,
        environment_profile_id: None,
    })
}

pub(super) fn wire_terminal_kind(
    kind: yoctui_model::TerminalCreationKind,
) -> yoctui_protocol::daemon::PtyKind {
    match kind {
        yoctui_model::TerminalCreationKind::BuildShell => {
            yoctui_protocol::daemon::PtyKind::BuildShell
        }
        yoctui_model::TerminalCreationKind::DevtoolShell => {
            yoctui_protocol::daemon::PtyKind::DevtoolShell
        }
        yoctui_model::TerminalCreationKind::Utility | yoctui_model::TerminalCreationKind::GitUi => {
            yoctui_protocol::daemon::PtyKind::Utility
        }
        yoctui_model::TerminalCreationKind::Devshell => yoctui_protocol::daemon::PtyKind::Devshell,
        yoctui_model::TerminalCreationKind::Menuconfig => {
            yoctui_protocol::daemon::PtyKind::Menuconfig
        }
        yoctui_model::TerminalCreationKind::QemuConsole => {
            yoctui_protocol::daemon::PtyKind::QemuConsole
        }
        yoctui_model::TerminalCreationKind::SshConsole => {
            yoctui_protocol::daemon::PtyKind::SshConsole
        }
    }
}

#[cfg(test)]
pub(super) fn prefix_daemon_command(
    app: &App,
    command: PrefixCommand,
) -> Result<Option<DaemonCommand>, ClientRuntimeError> {
    let daemon_command = match command {
        PrefixCommand::CreateSession => {
            let cwd = app
                .workspace
                .build_dir
                .as_ref()
                .ok_or(ClientRuntimeError::MissingBuildDirectory)?;
            DaemonCommand::CreatePty {
                name: "build shell".into(),
                kind: yoctui_protocol::daemon::PtyKind::BuildShell,
                cwd: cwd.display().to_string(),
                command: yoctui_protocol::daemon::PtyCommand {
                    program: "/bin/bash".into(),
                    arguments: vec!["-i".into()],
                    environment_profile_id: None,
                },
                dimensions: yoctui_protocol::daemon::TerminalDimensions {
                    columns: 120,
                    rows: 40,
                },
            }
        }
        PrefixCommand::TakeControl => {
            let session = app
                .selected_terminal_session()
                .filter(|session| matches!(session.lifecycle, ClientDaemonLifecycle::Running))
                .ok_or(ClientRuntimeError::MissingPtySession)?;
            let details = app
                .selected_terminal_details()
                .ok_or(ClientRuntimeError::MissingPtySession)?;
            DaemonCommand::TakePtyControl {
                session_id: yoctui_protocol::daemon::PtySessionId(session.id),
                expected_epoch: details.writer_epoch,
            }
        }
        PrefixCommand::CommandPalette
        | PrefixCommand::Help
        | PrefixCommand::OpenTerminalSessions
        | PrefixCommand::CopyMode
        | PrefixCommand::Search
        | PrefixCommand::Rename
        | PrefixCommand::ReleaseControl
        | PrefixCommand::Kill
        | PrefixCommand::Zoom => return Ok(None),
        PrefixCommand::RestoreEditor | PrefixCommand::WorkbenchActions => return Ok(None),
        PrefixCommand::NextSession
        | PrefixCommand::PreviousSession
        | PrefixCommand::SplitHorizontal
        | PrefixCommand::SplitVertical
        | PrefixCommand::ClosePane
        | PrefixCommand::Detach => return Ok(None),
    };
    Ok(Some(daemon_command))
}
