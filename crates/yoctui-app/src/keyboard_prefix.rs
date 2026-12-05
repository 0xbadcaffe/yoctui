use std::time::{Duration, Instant};

use crate::Input;

pub const DEFAULT_PREFIX_TIMEOUT: Duration = Duration::from_millis(1_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixCommand {
    CreateSession,
    NextSession,
    PreviousSession,
    SplitHorizontal,
    SplitVertical,
    ClosePane,
    Detach,
    CommandPalette,
    Help,
    TakeControl,
    OpenTerminalSessions,
    CopyMode,
    Search,
    Rename,
    ReleaseControl,
    Kill,
    Zoom,
    RestoreEditor,
    WorkbenchActions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixEvent {
    Awaiting,
    Command(PrefixCommand),
    SendEscape,
    Literal(Input),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixState {
    pending: bool,
    deadline: Option<Instant>,
    timeout: Duration,
}

impl Default for PrefixState {
    fn default() -> Self {
        Self::new(DEFAULT_PREFIX_TIMEOUT)
    }
}

impl PrefixState {
    pub const fn new(timeout: Duration) -> Self {
        Self {
            pending: false,
            deadline: None,
            timeout,
        }
    }

    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn feed(&mut self, input: Input, now: Instant) -> PrefixEvent {
        self.feed_in_scope(input, now, false)
    }

    pub fn feed_workbench_terminal(&mut self, input: Input, now: Instant) -> PrefixEvent {
        self.feed_in_scope(input, now, true)
    }

    fn feed_in_scope(
        &mut self,
        input: Input,
        now: Instant,
        workbench_terminal: bool,
    ) -> PrefixEvent {
        if self.pending && self.deadline.is_some_and(|deadline| now >= deadline) {
            self.reset();
        }
        if !self.pending {
            if input == Input::CtrlB {
                self.pending = true;
                self.deadline = Some(now + self.timeout);
                PrefixEvent::Awaiting
            } else {
                PrefixEvent::Literal(input)
            }
        } else {
            self.reset();
            if workbench_terminal {
                return match input {
                    Input::Char('m') => PrefixEvent::Command(PrefixCommand::WorkbenchActions),
                    other => PrefixEvent::Literal(other),
                };
            }
            match input {
                Input::Char('c') => PrefixEvent::Command(PrefixCommand::CreateSession),
                Input::Char('n') => PrefixEvent::Command(PrefixCommand::NextSession),
                Input::Char('p') => PrefixEvent::Command(PrefixCommand::PreviousSession),
                Input::Char('%') => PrefixEvent::Command(PrefixCommand::SplitHorizontal),
                Input::Char('"') => PrefixEvent::Command(PrefixCommand::SplitVertical),
                Input::Char('x') => PrefixEvent::Command(PrefixCommand::ClosePane),
                Input::Char('d') => PrefixEvent::Command(PrefixCommand::Detach),
                Input::Char(':') => PrefixEvent::Command(PrefixCommand::CommandPalette),
                Input::Char('?') => PrefixEvent::Command(PrefixCommand::Help),
                Input::Char('o') => PrefixEvent::Command(PrefixCommand::TakeControl),
                Input::Char('t') => PrefixEvent::Command(PrefixCommand::OpenTerminalSessions),
                Input::Char('e') => PrefixEvent::Command(PrefixCommand::RestoreEditor),
                Input::Char('[') => PrefixEvent::Command(PrefixCommand::CopyMode),
                Input::Char('/') => PrefixEvent::Command(PrefixCommand::Search),
                Input::Char('r') => PrefixEvent::Command(PrefixCommand::Rename),
                Input::Alt('o') | Input::Char('O') => {
                    PrefixEvent::Command(PrefixCommand::ReleaseControl)
                }
                Input::Alt('k') | Input::Char('K') => PrefixEvent::Command(PrefixCommand::Kill),
                Input::Char('z') => PrefixEvent::Command(PrefixCommand::Zoom),
                Input::Esc => PrefixEvent::SendEscape,
                // A second prefix sends a literal Ctrl+B to the terminal.
                Input::CtrlB => PrefixEvent::Literal(Input::CtrlB),
                other => PrefixEvent::Literal(other),
            }
        }
    }

    pub fn reset(&mut self) {
        self.pending = false;
        self.deadline = None;
    }
}

#[cfg(test)]
#[path = "tests/keyboard_prefix/mod.rs"]
mod tests;
