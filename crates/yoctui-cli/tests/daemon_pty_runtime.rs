#![cfg(unix)]

use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use yoctui_protocol::{
    daemon::{
        Capability, ClientHello, ClientId, ClientMessage, CommandRequest, DaemonCommand,
        DaemonSnapshot, ProtocolVersion, PtyCommand, PtyInput, PtyKind, PtyResize, PtyViewport,
        RequestId, ServerMessage, Subscription, TerminalDimensions,
    },
    daemon_ipc::{DaemonConnection, runtime_paths_for},
};

#[path = "daemon_pty_runtime/busy_console.rs"]
mod busy_console;
#[path = "daemon_pty_runtime/input_latency.rs"]
mod input_latency;
#[path = "daemon_pty_runtime/viewport_sequence.rs"]
mod viewport_sequence;

struct DaemonGuard {
    binary: PathBuf,
    runtime: PathBuf,
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        let _ = Command::new(&self.binary)
            .args(["daemon", "stop"])
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("XDG_STATE_HOME", self.runtime.join("state"))
            .output();
        let _ = fs::remove_dir_all(&self.runtime);
    }
}

fn attach(runtime: &Path) -> (DaemonConnection, u64) {
    attach_client(runtime, ClientId([7; 16]))
}

fn attach_client(runtime: &Path, client_id: ClientId) -> (DaemonConnection, u64) {
    let (connection, snapshot) = attach_client_with_snapshot(runtime, client_id);
    (connection, snapshot.sequence)
}

fn attach_client_with_snapshot(
    runtime: &Path,
    client_id: ClientId,
) -> (DaemonConnection, DaemonSnapshot) {
    let paths = runtime_paths_for(runtime.to_path_buf(), unsafe { libc::geteuid() }).unwrap();
    let mut connection = DaemonConnection::connect(&paths, Duration::from_secs(2)).unwrap();
    connection
        .set_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    connection
        .send(&ClientMessage::Hello(ClientHello {
            minimum_version: ProtocolVersion::CURRENT,
            maximum_version: ProtocolVersion::CURRENT,
            client_id,
            client_name: "pty-runtime-test".into(),
            capabilities: vec![
                Capability::StateSnapshots,
                Capability::IncrementalEvents,
                Capability::PtySessions,
                Capability::PtyWriterLease,
            ],
        }))
        .unwrap();
    assert!(matches!(
        connection.receive::<ServerMessage>().unwrap(),
        ServerMessage::Hello(_)
    ));
    connection
        .send(&ClientMessage::Attach {
            workspace: None,
            subscription: Subscription {
                state: true,
                jobs: true,
                logs: true,
                pty_sessions: Vec::new(),
            },
            resume: None,
        })
        .unwrap();
    let ServerMessage::Attached { snapshot, .. } = connection.receive::<ServerMessage>().unwrap()
    else {
        panic!("daemon did not return an attached snapshot");
    };
    (connection, snapshot)
}

fn receive_command_result(connection: &mut DaemonConnection) {
    for _ in 0..30 {
        match connection.receive::<ServerMessage>().unwrap() {
            ServerMessage::CommandResult(result) => {
                assert!(matches!(
                    result.outcome,
                    yoctui_protocol::daemon::CommandOutcome::Accepted
                ));
                return;
            }
            ServerMessage::Event(_)
            | ServerMessage::Snapshot(_)
            | ServerMessage::ResyncRequired { .. }
            | ServerMessage::Ping { .. } => {}
            other => panic!("expected command result, got {other:?}"),
        }
    }
    panic!("command result was not delivered");
}

#[test]
fn ux_terminal_real_pty_prompt_input_viewport_resize_rename_kill_and_close() {
    exercise_terminal_kind(PtyKind::BuildShell);
}

#[test]
fn image_console_real_pty_qemu_and_ssh_kinds_preserve_lifecycle_and_input() {
    // Real daemon and PTYs; deterministic shell stands in for external tools.
    // This is not evidence of booting QEMU or connecting to a real SSH target.
    for kind in [PtyKind::QemuConsole, PtyKind::SshConsole] {
        exercise_terminal_kind(kind);
    }
}

fn exercise_terminal_kind(kind: PtyKind) {
    let binary = PathBuf::from(env!("CARGO_BIN_EXE_yoctui"));
    let runtime = std::env::temp_dir().join(format!(
        "yoctui-cli-daemon-pty-runtime-{kind:?}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&runtime);
    fs::DirBuilder::new().mode(0o700).create(&runtime).unwrap();
    let _guard = DaemonGuard {
        binary: binary.clone(),
        runtime: runtime.clone(),
    };
    let start = Command::new(&binary)
        .args(["daemon", "start"])
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("XDG_STATE_HOME", runtime.join("state"))
        .output()
        .unwrap();
    assert!(
        start.status.success(),
        "{}",
        String::from_utf8_lossy(&start.stderr)
    );

    let (mut connection, attached_sequence) = attach(&runtime);
    let cwd = runtime.join("pty-work");
    fs::create_dir_all(&cwd).unwrap();
    connection
        .send(&ClientMessage::Command(CommandRequest {
            request_id: RequestId(1),
            expected_generation: None,
            command: DaemonCommand::CreatePty {
                name: "test shell".into(),
                kind,
                cwd: cwd.display().to_string(),
                command: PtyCommand {
                    program: "/bin/sh".into(),
                    arguments: vec![
                        "-c".into(),
                        "i=0; while [ \"$i\" -lt 75 ]; do printf 'history %s\\n' \"$i\"; i=$((i+1)); done; printf ready; while read line; do printf \"seen:%s\\n\" \"$line\"; done"
                            .into(),
                    ],
                    environment_profile_id: None,
                },
                dimensions: TerminalDimensions {
                    columns: 80,
                    rows: 24,
                },
            },
        }))
        .unwrap();
    let mut saw_create_event = false;
    for _ in 0..30 {
        match connection.receive::<ServerMessage>().unwrap() {
            ServerMessage::Event(event) => {
                assert_eq!(event.sequence, attached_sequence + 1);
                saw_create_event = true;
            }
            ServerMessage::CommandResult(result) => {
                assert!(matches!(
                    result.outcome,
                    yoctui_protocol::daemon::CommandOutcome::Accepted
                ));
                break;
            }
            ServerMessage::Ping { .. } => {}
            other => panic!("expected create event or command result, got {other:?}"),
        }
    }
    assert!(
        saw_create_event,
        "PTY creation event skipped the requesting client"
    );
    connection
        .send(&ClientMessage::Attach {
            workspace: None,
            subscription: Subscription {
                state: true,
                jobs: false,
                logs: false,
                pty_sessions: vec![yoctui_protocol::daemon::PtySessionId(1)],
            },
            resume: None,
        })
        .unwrap();
    let mut running = false;
    // A queued PtyChanged event can precede the subscription's Attached reply.
    // Consume that reply before issuing the next command; otherwise its snapshot
    // is mistaken for a command result under different process scheduling.
    let mut subscription_attached = false;
    for _ in 0..20 {
        match connection.receive::<ServerMessage>().unwrap() {
            ServerMessage::Attached { snapshot, .. } => {
                subscription_attached = true;
                running = snapshot.pty_sessions.iter().any(|session| {
                    assert_eq!(session.kind, kind);
                    session.lifecycle == yoctui_protocol::daemon::LifecycleState::Running
                });
            }
            ServerMessage::Event(event) => {
                if let yoctui_protocol::daemon::DaemonEvent::PtyChanged(session) = event.event {
                    running = session.lifecycle == yoctui_protocol::daemon::LifecycleState::Running;
                }
            }
            _ => {}
        }
        if running && subscription_attached {
            break;
        }
    }
    assert!(running, "PTY did not reach running state");
    assert!(subscription_attached, "PTY subscription did not attach");
    connection
        .send(&ClientMessage::Command(CommandRequest {
            request_id: RequestId(2),
            expected_generation: None,
            command: DaemonCommand::TakePtyControl {
                session_id: yoctui_protocol::daemon::PtySessionId(1),
                expected_epoch: 0,
            },
        }))
        .unwrap();
    receive_command_result(&mut connection);
    connection
        .send(&ClientMessage::PtyInput(PtyInput {
            request_id: RequestId(3),
            session_id: yoctui_protocol::daemon::PtySessionId(1),
            writer_epoch: 1,
            bytes: b"hello\n".to_vec(),
        }))
        .unwrap();
    receive_command_result(&mut connection);
    connection
        .send(&ClientMessage::PtyResize(PtyResize {
            request_id: RequestId(4),
            session_id: yoctui_protocol::daemon::PtySessionId(1),
            writer_epoch: 1,
            dimensions: TerminalDimensions {
                columns: 100,
                rows: 30,
            },
        }))
        .unwrap();
    receive_command_result(&mut connection);

    viewport_sequence::assert_ordered_after_viewport(&mut connection);
    if kind == PtyKind::BuildShell {
        viewport_sequence::assert_private_viewport(&mut connection, &runtime);
    }
    connection
        .send(&ClientMessage::Command(CommandRequest {
            request_id: RequestId(6),
            expected_generation: None,
            command: DaemonCommand::RenamePty {
                session_id: yoctui_protocol::daemon::PtySessionId(1),
                name: "renamed shell".into(),
            },
        }))
        .unwrap();
    receive_command_result(&mut connection);
    connection
        .send(&ClientMessage::Command(CommandRequest {
            request_id: RequestId(7),
            expected_generation: None,
            command: DaemonCommand::TerminatePty {
                session_id: yoctui_protocol::daemon::PtySessionId(1),
                force: true,
                confirmation: None,
            },
        }))
        .unwrap();
    receive_command_result(&mut connection);

    let mut exited = false;
    for _ in 0..30 {
        match connection.receive::<ServerMessage>().unwrap() {
            ServerMessage::Event(event) => {
                if let yoctui_protocol::daemon::DaemonEvent::PtyChanged(session) = event.event {
                    exited = matches!(
                        session.lifecycle,
                        yoctui_protocol::daemon::LifecycleState::Exited
                            | yoctui_protocol::daemon::LifecycleState::Lost
                    );
                }
            }
            ServerMessage::Snapshot(snapshot) => {
                exited = snapshot.pty_sessions.iter().any(|session| {
                    matches!(
                        session.lifecycle,
                        yoctui_protocol::daemon::LifecycleState::Exited
                            | yoctui_protocol::daemon::LifecycleState::Lost
                    )
                });
            }
            ServerMessage::ResyncRequired { .. }
            | ServerMessage::Ping { .. }
            | ServerMessage::CommandResult(_) => {}
            other => panic!("expected terminal event, got {other:?}"),
        }
        if exited {
            break;
        }
    }
    assert!(
        exited,
        "terminated PTY did not report an honest terminal state"
    );
    connection
        .send(&ClientMessage::Command(CommandRequest {
            request_id: RequestId(8),
            expected_generation: None,
            command: DaemonCommand::ClosePty {
                session_id: yoctui_protocol::daemon::PtySessionId(1),
            },
        }))
        .unwrap();
    receive_command_result(&mut connection);
}
