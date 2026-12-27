//! Bounded client-local presentation state for daemon-owned terminal sessions.

use std::path::PathBuf;

pub const MAX_TERMINAL_SEARCH_BYTES: usize = 256;
pub const MAX_TERMINAL_RENAME_BYTES: usize = 128;
pub const MAX_TERMINAL_PASTE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalWorkbenchMode {
    #[default]
    Live,
    Copy,
    Search,
    Rename,
    PasteReview,
    KillConfirmation,
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TerminalWorkbenchState {
    pub mode: TerminalWorkbenchMode,
    /// Client-local browser; daemon sessions and retained history stay intact.
    pub browser_open: bool,
    pub awaiting_session: bool,
    /// One confirmed embedded launch, only while this exact dialog and daemon remain current.
    pub waiting_menuconfig: Option<(crate::DaemonModelInstanceId, TerminalLaunchDialog)>,
    /// IDs are monotonic within one daemon; vector positions change on eviction.
    pub awaiting_after_session: Option<u64>,
    pub retain_created_output: bool,
    pub retained_output_session: Option<u64>,
    pub single_session: bool,
    /// Do not reuse a writer lease while its release awaits daemon evidence.
    pub releasing_writer: Option<(u64, u64)>,
    pub reopen_after_release: bool,
    pub query: String,
    pub rename: String,
    pub pending_paste: Vec<u8>,
    pub scrollback_offset: usize,
    pub history_screen: Option<(crate::DaemonModelInstanceId, crate::ClientDaemonPtyScreen)>,
    pub copy_row: usize,
    pub client_id: Option<[u8; 16]>,
    pub pane_sessions: Vec<(crate::PaneId, Option<u64>)>,
    pub pane_daemon_instance: Option<crate::DaemonModelInstanceId>,
    pub kill_target: Option<TerminalKillTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalKillTarget {
    pub daemon_instance: Option<crate::DaemonModelInstanceId>,
    pub session_id: u64,
    pub name: String,
    pub pane: crate::PaneId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalLaunchRequest {
    pub name: String,
    pub kind: TerminalCreationKind,
    pub cwd: PathBuf,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub completion: Option<TerminalCompletion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalCompletion {
    SetupChanged {
        profile: crate::BuildEnvironmentProfile,
    },
    ReturnEditor {
        path: PathBuf,
        name: String,
    },
    OpenDeviceTree {
        component: crate::PlatformComponent,
        path: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalLaunchDestination {
    #[default]
    Embedded,
    Detached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetachedTerminalAvailability {
    Available { launcher: String },
    Unavailable { reason: String },
}

impl Default for DetachedTerminalAvailability {
    fn default() -> Self {
        Self::Unavailable {
            reason: "No graphical terminal emulator has been detected.".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalLaunchDialog {
    pub request: TerminalLaunchRequest,
    pub destination: TerminalLaunchDestination,
    pub output_must_not_exist: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalEffect {
    Create {
        name: String,
        kind: TerminalCreationKind,
        cwd: PathBuf,
        program: PathBuf,
        arguments: Vec<String>,
        completion: Option<TerminalCompletion>,
    },
    TakeControl {
        session_id: u64,
        expected_epoch: u64,
    },
    ReleaseControl {
        session_id: u64,
        writer_epoch: u64,
    },
    Input {
        session_id: u64,
        writer_epoch: u64,
        bytes: Vec<u8>,
    },
    Viewport {
        session_id: u64,
        scrollback_offset: usize,
    },
    Rename {
        session_id: u64,
        name: String,
    },
    Terminate {
        session_id: u64,
    },
    Close {
        session_id: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalCreationKind {
    BuildShell,
    DevtoolShell,
    Utility,
    GitUi,
    Devshell,
    Menuconfig,
    QemuConsole,
    SshConsole,
}

impl TerminalWorkbenchState {
    pub fn reset_transient_mode(&mut self) {
        self.mode = TerminalWorkbenchMode::Live;
        self.rename.clear();
        self.pending_paste.clear();
        self.kill_target = None;
        self.clear_history_view();
    }

    pub fn clear_history_view(&mut self) {
        self.scrollback_offset = 0;
        self.history_screen = None;
    }

    pub fn append_query(&mut self, character: char) -> bool {
        append_bounded(&mut self.query, character, MAX_TERMINAL_SEARCH_BYTES)
    }

    pub fn backspace_query(&mut self) {
        self.query.pop();
    }

    pub fn append_rename(&mut self, character: char) -> bool {
        !character.is_control()
            && append_bounded(&mut self.rename, character, MAX_TERMINAL_RENAME_BYTES)
    }

    pub fn backspace_rename(&mut self) {
        self.rename.pop();
    }

    pub fn stage_paste(&mut self, text: &str) -> bool {
        if text.is_empty() || text.len() > MAX_TERMINAL_PASTE_BYTES {
            return false;
        }
        self.pending_paste.clear();
        self.pending_paste.extend_from_slice(text.as_bytes());
        self.mode = TerminalWorkbenchMode::PasteReview;
        true
    }

    pub fn set_scrollback_offset(&mut self, offset: usize, retained_lines: usize) {
        self.scrollback_offset = offset.min(retained_lines);
        self.copy_row = self.copy_row.min(retained_lines);
    }
}

fn append_bounded(value: &mut String, character: char, maximum: usize) -> bool {
    let next = value.len().saturating_add(character.len_utf8());
    if next > maximum {
        return false;
    }
    value.push(character);
    true
}

#[cfg(test)]
#[path = "tests/terminal_workbench/mod.rs"]
mod tests;
