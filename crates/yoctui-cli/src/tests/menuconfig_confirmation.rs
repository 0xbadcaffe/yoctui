#[test]
fn inspection_lease_menuconfig_resumes_once_only_for_original_session() {
    use super::super::terminal_launch_dialog::resume_confirmation;
    let mut app = chooser(
        TerminalCreationKind::Menuconfig,
        TerminalLaunchDestination::Embedded,
    );
    app.screen = Screen::Kernel;
    app.workspace.build_dir = Some("/selected/build".into());
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.daemon.instance_id = Some(yoctui_model::DaemonModelInstanceId([2; 16]));
    assert!(hold_pending_inspection_launch(
        &mut app,
        true,
        true,
        Input::Enter
    ));
    assert!(app.terminal.waiting_menuconfig.is_some());
    assert!(!resume_confirmation(&mut app, true, true));
    let mut stale = app.clone();
    stale.daemon.instance_id = None;
    assert!(!resume_confirmation(&mut stale, true, false));
    assert!(stale.terminal.waiting_menuconfig.is_none());
    let mut cancelled = app.clone();
    cancelled.dialogs.clear();
    assert!(!resume_confirmation(&mut cancelled, true, false));
    assert!(resume_confirmation(&mut app, true, false));
    assert!(!resume_confirmation(&mut app, true, false));
}
