use std::time::Instant;
use yoctui_model::{PtySessionKind, PtySessionSpec};
use yoctui_protocol::daemon::MAX_PTY_OUTPUT_EVENT_BYTES;

use super::menuconfig_failure_prompt::MenuconfigFailurePrompt;
use super::{
    Control, ControlMessage, DaemonPtyEvent, DaemonPtySupervisor, PTY_SCREEN_MIN_INTERVAL,
    PTY_TERMINATION_TIMEOUT, PTY_UNATTENDED_SCREEN_INTERVAL, Response, SessionHandle,
    request_validation::inherited_environment,
    terminal_mapping::{snapshot_to_wire, terminal_to_wire},
};
use crate::pty_attach::{DaemonPtySession, PtyAttachEvent};

impl DaemonPtySupervisor {
    pub(super) fn start_spec(&mut self, spec: PtySessionSpec) -> Result<(), String> {
        let id = spec.id;
        if id.0 == 0 || self.sessions.contains_key(&id) {
            return Err(format!("PTY session {} already exists or is invalid", id.0));
        }
        self.reserve_capacity()?;
        let (control_tx, mut control_rx): (
            tokio::sync::mpsc::UnboundedSender<ControlMessage>,
            tokio::sync::mpsc::UnboundedReceiver<ControlMessage>,
        ) = tokio::sync::mpsc::unbounded_channel();
        let event_tx = self.tx.clone();
        let state_tx = self.state_tx.clone();
        let session_id = spec.id;
        let acknowledge_failure = spec.kind == PtySessionKind::Menuconfig;
        tokio::spawn(async move {
            let mut session = match DaemonPtySession::start(
                spec,
                inherited_environment(),
                2_000,
                PTY_TERMINATION_TIMEOUT,
            )
            .await
            {
                Ok(session) => session,
                Err(error) => {
                    let _ = event_tx.send(DaemonPtyEvent::Lost {
                        session_id,
                        message: error.to_string(),
                    });
                    return;
                }
            };
            if let Ok(listing) = session.listing() {
                let _ = state_tx.send(DaemonPtyEvent::Started {
                    session_id,
                    snapshot: snapshot_to_wire(&listing),
                });
            }
            // A detached child still runs and keeps scrollback. Throttle its
            // full-screen previews so it cannot crowd out interactive input.
            let mut screen_interval = PTY_UNATTENDED_SCREEN_INTERVAL;
            let mut last_screen_publish = None;
            let mut screen_flush_pending = false;
            let mut failure_prompt = acknowledge_failure.then(MenuconfigFailurePrompt::default);
            let mut completed = false;
            loop {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep_until(
                        tokio::time::Instant::from_std(
                            last_screen_publish.map_or_else(Instant::now, |last| last + screen_interval)
                        )
                    ), if screen_flush_pending => {
                        if let Ok(snapshot) = session.snapshot(0) {
                            let screen = terminal_to_wire(session_id, &snapshot.terminal);
                            let _ = event_tx.send(DaemonPtyEvent::Screen(screen));
                            last_screen_publish = Some(Instant::now());
                        }
                        screen_flush_pending = false;
                    }
                    control = control_rx.recv() => {
                        let Some((control, response)) = control else { return; };
                        if matches!(&control, Control::Terminate) {
                            if completed {
                                let _ = response.send(Ok(Response::Unit));
                                continue;
                            }
                            let result = session.terminate().await.map(|_| Response::Unit);
                            let snapshot = session.snapshot(0).ok();
                            let succeeded = result.is_ok();
                            let _ = response.send(result.map_err(|error| error.to_string()));
                            if succeeded {
                                let exit_code = snapshot.as_ref().and_then(|snapshot| {
                                    snapshot.listing.exit_status.and_then(|status| match status {
                                        yoctui_model::PtyExitStatus::Code(code) => Some(code),
                                        yoctui_model::PtyExitStatus::Signal(_) => None,
                                    })
                                });
                                let screen = snapshot.as_ref().map(|snapshot| {
                                    terminal_to_wire(session_id, &snapshot.terminal)
                                });
                                let _ = event_tx.send(DaemonPtyEvent::Exited {
                                    session_id,
                                    exit_code,
                                    screen,
                                });
                                completed = true;
                                screen_flush_pending = false;
                            }
                            continue;
                        }
                        // Input and viewport reads do not change lease/lifecycle
                        // metadata. Do not publish a state update for every key.
                        let metadata_changed = !matches!(&control, Control::Input(..) | Control::Snapshot(..));
                        let refresh_screen = matches!(&control, Control::Attach(..) | Control::Resize(..));
                        let result = match control {
                            Control::Attach(client) => session.attach(client).map(|_| Response::Unit),
                            Control::Detach(client) => session.detach(client).map(|_| Response::Unit),
                            Control::Take(client, epoch) => session.take_control(client, epoch).and_then(|epoch| {
                                session.listing().map(|listing| Response::Epoch(epoch, Box::new(snapshot_to_wire(&listing))))
                            }),
                            Control::Release(client, epoch) => session.release_control(client, epoch).map(|_| Response::Unit),
                            Control::Input(client, epoch, bytes) => session.input(client, epoch, &bytes).await.map(|_| Response::Unit),
                            Control::Resize(client, epoch, dimensions) => session.resize(client, epoch, dimensions).map(|_| Response::Unit),
                            Control::Snapshot(offset) => session.snapshot(offset).map(|snapshot| Response::Screen(Box::new(terminal_to_wire(session_id, &snapshot.terminal)))),
                            Control::Rename(name) => session.rename(name).map(|_| Response::Unit),
                            Control::Terminate => unreachable!("handled above"),
                        };
                        let refresh_screen = refresh_screen && result.is_ok();
                        let _ = response.send(result.map_err(|error| error.to_string()));
                        if metadata_changed && let Ok(listing) = session.listing() {
                            screen_interval = if listing.viewers == 0 {
                                PTY_UNATTENDED_SCREEN_INTERVAL
                            } else {
                                PTY_SCREEN_MIN_INTERVAL
                            };
                            let _ = state_tx.send(DaemonPtyEvent::Changed { session_id, snapshot: snapshot_to_wire(&listing) });
                        }
                        if refresh_screen && let Ok(snapshot) = session.snapshot(0) {
                            let _ = event_tx.send(DaemonPtyEvent::Screen(
                                terminal_to_wire(session_id, &snapshot.terminal),
                            ));
                            last_screen_publish = Some(Instant::now());
                            screen_flush_pending = false;
                        }
                    }
                    event = session.next_event(), if !completed => {
                        match event {
                            Ok(PtyAttachEvent::Started) => {}
                            Ok(PtyAttachEvent::Output { mut bytes, .. }) => {
                                let needs_acknowledgement = failure_prompt
                                    .as_mut()
                                    .is_some_and(|prompt| prompt.observe(&bytes));
                                if needs_acknowledgement
                                    && let Err(error) = session.supervisor_input(b"\n").await
                                {
                                    let _ = event_tx.send(DaemonPtyEvent::Lost {
                                        session_id,
                                        message: format!("could not acknowledge failed menuconfig: {error}"),
                                    });
                                    return;
                                }
                                bytes.truncate(MAX_PTY_OUTPUT_EVENT_BYTES);
                                let screen = last_screen_publish
                                    .is_none_or(|last| last.elapsed() >= screen_interval)
                                    .then(|| session.snapshot(0).ok())
                                    .flatten()
                                    .map(|snapshot| terminal_to_wire(session_id, &snapshot.terminal));
                                if screen.is_some() {
                                    last_screen_publish = Some(Instant::now());
                                    screen_flush_pending = false;
                                } else {
                                    screen_flush_pending = true;
                                }
                                let _ = event_tx.send(DaemonPtyEvent::Output { session_id, bytes, screen });
                            }
                            Ok(PtyAttachEvent::Exited(status)) => {
                                let code = match status { yoctui_model::PtyExitStatus::Code(code) => Some(code), yoctui_model::PtyExitStatus::Signal(_) => None };
                                let screen = session
                                    .snapshot(0)
                                    .ok()
                                    .map(|snapshot| terminal_to_wire(session_id, &snapshot.terminal));
                                let _ = event_tx.send(DaemonPtyEvent::Exited { session_id, exit_code: code, screen });
                                // Retain the bounded emulator for read-only
                                // snapshot/search requests; do not poll an
                                // ended child (which would spin on EOF).
                                completed = true;
                                screen_flush_pending = false;
                            }
                            Ok(PtyAttachEvent::Lost { message }) => {
                                let _ = event_tx.send(DaemonPtyEvent::Lost { session_id, message });
                                return;
                            }
                            Err(message) => {
                                let _ = event_tx.send(DaemonPtyEvent::Lost { session_id, message: message.to_string() });
                                return;
                            }
                        }
                    }
                }
            }
        });
        self.sessions.insert(
            id,
            SessionHandle {
                control: control_tx,
                ended_at: None,
            },
        );
        Ok(())
    }
}
