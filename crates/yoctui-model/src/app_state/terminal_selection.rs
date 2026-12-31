impl App {
    pub fn selected_terminal_index(&self) -> Option<usize> {
        self.embedded_platform_terminal()
            .and_then(|terminal| terminal.session_id)
            .and_then(|id| {
                self.daemon
                    .pty_sessions
                    .iter()
                    .position(|session| session.id == id)
            })
            .or_else(|| {
                if !self.terminal.pane_sessions.is_empty()
                    && self.terminal.pane_daemon_instance != self.daemon.instance_id
                {
                    return None;
                }
                if let Some((_, session)) = self
                    .terminal
                    .pane_sessions
                    .iter()
                    .find(|(pane, _)| *pane == self.pane_layout.focused)
                {
                    return session.and_then(|id| {
                        self.daemon
                            .pty_sessions
                            .iter()
                            .position(|session| session.id == id)
                    });
                }
                (self.pty_selection < self.daemon.pty_sessions.len()).then_some(self.pty_selection)
            })
    }

    pub fn selected_terminal_session(&self) -> Option<&ClientDaemonPtySummary> {
        self.selected_terminal_index()
            .and_then(|index| self.daemon.pty_sessions.get(index))
    }

    pub fn selected_terminal_screen(&self) -> Option<&ClientDaemonPtyScreen> {
        let id = self.selected_terminal_session()?.id;
        self.terminal_screen(id)
    }

    pub fn terminal_screen(&self, id: u64) -> Option<&ClientDaemonPtyScreen> {
        if self.terminal.scrollback_offset > 0
            && let Some((instance, screen)) = &self.terminal.history_screen
            && Some(*instance) == self.daemon.instance_id
            && screen.session_id == id
            && self.selected_terminal_session().is_some_and(|session| session.id == id)
        {
            return Some(screen);
        }
        self.daemon
            .pty_screens
            .iter()
            .find(|screen| screen.session_id == id)
    }

    pub fn selected_terminal_details(&self) -> Option<&ClientDaemonPtyDetails> {
        let id = self.selected_terminal_session()?.id;
        self.daemon
            .pty_details
            .iter()
            .find(|details| details.id == id)
    }

    pub fn selected_terminal_is_writer(&self) -> bool {
        self.daemon.status == ClientReplicaStatus::Current
            && self
                .selected_terminal_session()
                .is_some_and(|session| session.lifecycle == ClientDaemonLifecycle::Running)
            && self.selected_terminal_details().is_some_and(|details| {
                self.terminal.client_id.is_some() && details.writer == self.terminal.client_id
                    && self.terminal.releasing_writer != Some((details.id, details.writer_epoch))
            })
    }

    pub fn selected_terminal_is_menuconfig(&self) -> bool {
        self.selected_terminal_details()
            .is_some_and(|details| details.kind == ClientDaemonPtyKind::Menuconfig)
    }

    /// Layout hint only: legacy daemons expose managed GitUI as Utility.
    /// Reserved launch labels never grant writer or executable authority.
    pub fn selected_terminal_is_gitui(&self) -> bool {
        self.selected_terminal_details().is_some_and(|details| details.kind == ClientDaemonPtyKind::Utility)
            && self.selected_terminal_session().is_some_and(|session| {
                session.name == "GitUI · source"
                    || ["GitUI · editor ", "GitUI · devtool "].iter().any(|prefix|
                        session.name.strip_prefix(prefix).is_some_and(|suffix| !suffix.is_empty()))
            })
    }

    pub fn selected_terminal_uses_native_workspace(&self) -> bool {
        self.selected_terminal_is_menuconfig() || self.selected_terminal_is_gitui()
    }

    pub fn begin_platform_menuconfig(&mut self, screen: Screen, name: String) {
        let terminal = match screen {
            Screen::Kernel => &mut self.kernel.menuconfig_terminal,
            Screen::Firmware => &mut self.firmware.menuconfig_terminal,
            _ => return,
        };
        *terminal = PlatformTerminalState {
            name: Some(name),
            prior_session_ids: self
                .daemon
                .pty_sessions
                .iter()
                .map(|session| session.id)
                .collect(),
            session_id: None,
            writer_control_requested: false,
            foreground: true,
        };
        self.focus = FocusTarget::Workspace;
        self.terminal.mode = TerminalWorkbenchMode::Live;
    }

    pub fn reconcile_platform_menuconfigs(&mut self) {
        reconcile_platform_terminal(
            &mut self.kernel,
            &self.daemon,
            self.workspace.build_dir.as_deref(),
            "kernel menuconfig",
        );
        reconcile_platform_terminal(
            &mut self.firmware,
            &self.daemon,
            self.workspace.build_dir.as_deref(),
            "u-boot menuconfig",
        );
    }

    pub fn cancel_pending_platform_menuconfig(&mut self) {
        for terminal in [
            &mut self.kernel.menuconfig_terminal,
            &mut self.firmware.menuconfig_terminal,
        ] {
            if terminal.name.is_some() && terminal.session_id.is_none() {
                *terminal = PlatformTerminalState::default();
            }
        }
    }

    pub fn platform_menuconfig_pending(&self) -> bool {
        self.embedded_platform_terminal()
            .is_some_and(|terminal| terminal.name.is_some() && terminal.session_id.is_none())
    }

    pub fn platform_menuconfig_visible(&self) -> bool {
        self.embedded_platform_terminal()
            // A running relay is not yet an interactive menu. Keep the normal
            // workbench and its navigation until ncurses publishes its screen.
            .filter(|terminal| terminal.foreground && !platform_terminal_waiting(terminal, &self.daemon))
            .and_then(|terminal| terminal.session_id)
            .is_some_and(|id| {
                self.daemon
                    .pty_sessions
                    .iter()
                    .any(|session| session.id == id && !session.lifecycle.is_terminal())
            })
    }

    pub fn platform_menuconfig_auto_open(&self) -> bool {
        self.embedded_platform_terminal().is_some_and(|terminal| terminal.foreground)
    }

    // A menuconfig relay keeps BitBake's server busy until ncurses exits.
    // An inspection of either provider would wait for that same server.
    pub fn platform_menuconfig_busy(&self) -> bool {
        [&self.kernel.menuconfig_terminal, &self.firmware.menuconfig_terminal]
            .iter()
            .any(|terminal| terminal.name.is_some())
    }

    pub fn platform_menuconfig_preparing(&self) -> bool {
        self.embedded_platform_terminal()
            .is_some_and(|terminal| platform_terminal_waiting(terminal, &self.daemon))
    }

    pub fn platform_menuconfig_running(&self) -> bool {
        self.embedded_platform_terminal()
            .and_then(|terminal| terminal.session_id)
            .is_some_and(|id| {
                self.daemon
                    .pty_sessions
                    .iter()
                    .any(|session| session.id == id && !session.lifecycle.is_terminal())
            })
    }

    pub fn platform_menuconfig_hidden(&self) -> bool {
        self.platform_menuconfig_running() && !self.platform_menuconfig_visible()
    }

    pub fn toggle_platform_menuconfig_foreground(&mut self) {
        let running = self.platform_menuconfig_running();
        let terminal = match self.screen {
            Screen::Kernel => &mut self.kernel.menuconfig_terminal,
            Screen::Firmware => &mut self.firmware.menuconfig_terminal,
            _ => return,
        };
        if running {
            terminal.foreground = !terminal.foreground;
            if terminal.foreground {
                terminal.writer_control_requested = false;
                self.focus = FocusTarget::Workspace;
                self.terminal.mode = TerminalWorkbenchMode::Live;
            }
        }
    }

    pub fn platform_menuconfig_waiting(&self) -> bool {
        [
            (&self.kernel.menuconfig_terminal, "Kernel"),
            (&self.firmware.menuconfig_terminal, "U-Boot"),
        ]
        .into_iter()
        .any(|(terminal, _)| platform_terminal_waiting(terminal, &self.daemon))
    }

    pub fn platform_menuconfig_waiting_label(&self) -> Option<String> {
        [
            (&self.kernel.menuconfig_terminal, "Kernel"),
            (&self.firmware.menuconfig_terminal, "U-Boot"),
        ]
        .into_iter()
        .find(|(terminal, _)| platform_terminal_waiting(terminal, &self.daemon))
        .map(|(terminal, label)| {
            let mut message = format!("Starting {label} menuconfig");
            if let Some(id) = terminal.session_id
                && let Some(screen) = self.daemon.pty_screens.iter().find(|screen| screen.session_id == id)
                && let Some(seconds) = screen.rows.iter().find_map(|row| {
                    row.trim().strip_prefix("BitBake waiting: ")?.strip_suffix('s')?.parse::<u64>().ok()
                })
            {
                message.push_str(&format!(" · {}m {:02}s", seconds / 60, seconds % 60));
            }
            message
        })
    }

    pub fn embedded_platform_terminal_label(&self) -> Option<&'static str> {
        match self.screen {
            Screen::Kernel if self.platform_menuconfig_visible() => Some("Kernel menuconfig"),
            Screen::Firmware if self.platform_menuconfig_visible() => Some("U-Boot menuconfig"),
            _ => None,
        }
    }

    pub fn pending_platform_writer_effect(&mut self) -> Option<TerminalEffect> {
        let client_id = self.terminal.client_id?;
        for terminal in [
            &mut self.kernel.menuconfig_terminal,
            &mut self.firmware.menuconfig_terminal,
        ] {
            if !terminal.foreground {
                continue;
            }
            let Some(session_id) = terminal.session_id else {
                continue;
            };
            let Some(session) = self
                .daemon
                .pty_sessions
                .iter()
                .find(|session| session.id == session_id)
            else {
                continue;
            };
            let Some(details) = self
                .daemon
                .pty_details
                .iter()
                .find(|details| details.id == session_id)
            else {
                continue;
            };
            if details.writer == Some(client_id) {
                terminal.writer_control_requested = true;
                continue;
            }
            if session.lifecycle == ClientDaemonLifecycle::Running
                && details.writer.is_none()
                && !terminal.writer_control_requested
            {
                terminal.writer_control_requested = true;
                return Some(TerminalEffect::TakeControl {
                    session_id,
                    expected_epoch: details.writer_epoch,
                });
            }
        }
        None
    }

    pub fn retry_platform_writer_control(&mut self, session_id: u64) {
        for terminal in [
            &mut self.kernel.menuconfig_terminal,
            &mut self.firmware.menuconfig_terminal,
        ] {
            if terminal.session_id == Some(session_id) {
                terminal.writer_control_requested = false;
            }
        }
    }

    fn embedded_platform_terminal(&self) -> Option<&PlatformTerminalState> {
        match self.screen {
            Screen::Kernel => Some(&self.kernel.menuconfig_terminal),
            Screen::Firmware => Some(&self.firmware.menuconfig_terminal),
            _ => None,
        }
    }
}

fn reconcile_platform_terminal(
    workbench: &mut PlatformWorkbench,
    daemon: &ClientDaemonView,
    build_dir: Option<&Path>,
    platform_name: &str,
) {
    if daemon.status != ClientReplicaStatus::Current {
        return;
    }
    let terminal = &mut workbench.menuconfig_terminal;
    if terminal.name.is_none() {
        let recovered = daemon
            .pty_sessions
            .iter()
            .filter(|session| {
                session.name == platform_name
                    && !session.lifecycle.is_terminal()
                    && daemon.pty_details.iter().any(|details| {
                        details.id == session.id
                            && details.kind == ClientDaemonPtyKind::Menuconfig
                            && build_dir == Some(Path::new(&details.cwd))
                    })
            })
            .max_by_key(|session| {
                (
                    daemon
                        .pty_screens
                        .iter()
                        .any(|screen| screen.session_id == session.id && screen.application_cursor),
                    session.id,
                )
            });
        if let Some(session) = recovered {
            terminal.name = Some(session.name.clone());
            terminal.session_id = Some(session.id);
        }
        return;
    }
    if let Some(session_id) = terminal.session_id {
        let Some(session) = daemon
            .pty_sessions
            .iter()
            .find(|session| session.id == session_id)
        else {
            *terminal = PlatformTerminalState::default();
            return;
        };
        if session.lifecycle.is_terminal() {
            // The first successful menuconfig can create the recipe's source
            // and build roots. The pre-launch inventory is now stale.
            if session.lifecycle == ClientDaemonLifecycle::Exited
                && daemon.pty_details.iter().any(|details| {
                    details.id == session_id
                        && details.kind == ClientDaemonPtyKind::Menuconfig
                        && details.exit_code == Some(0)
                        && build_dir == Some(Path::new(&details.cwd))
                })
            {
                workbench.inventory = PlatformInventoryState::NotLoaded;
                workbench.refresh_after_menuconfig = true;
            }
            *terminal = PlatformTerminalState::default();
        }
        return;
    }
    let Some(name) = terminal.name.as_deref() else {
        return;
    };
    terminal.session_id = daemon
        .pty_sessions
        .iter()
        .find(|session| {
            session.name == name
                && !terminal.prior_session_ids.contains(&session.id)
                && daemon.pty_details.iter().any(|details| {
                    details.id == session.id && details.kind == ClientDaemonPtyKind::Menuconfig
                })
        })
        .map(|session| session.id);
}

fn platform_terminal_waiting(terminal: &PlatformTerminalState, daemon: &ClientDaemonView) -> bool {
    let Some(_) = terminal.name.as_ref() else {
        return false;
    };
    let Some(session_id) = terminal.session_id else {
        return true;
    };
    let running = daemon.pty_sessions.iter().any(|session| {
        session.id == session_id && session.lifecycle == ClientDaemonLifecycle::Running
    });
    let screen_ready = daemon.pty_screens.iter().any(|screen| {
        screen.session_id == session_id
            && screen.application_cursor
            && screen.rows.iter().any(|row| !row.trim().is_empty())
    });
    !running || !screen_ready
}
