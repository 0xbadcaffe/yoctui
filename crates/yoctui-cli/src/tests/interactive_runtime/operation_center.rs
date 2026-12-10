use super::*;
use yoctui_model::{
    ClientDaemonJobKind, ClientDaemonJobSummary, ClientDaemonLifecycle, ClientReplicaStatus,
};

#[test]
fn progress_and_outcome_survive_a_workspace_switch() {
    let mut app = App::new(16, 8_192);
    let mut center = OperationCenter::default();
    let now = Instant::now();
    let key = Key::Workspace("Inspect kernel");
    center.observe(
        key,
        "Inspect kernel",
        Screen::Kernel,
        State::Active {
            stage: "Locate artifacts",
            units: Some((3, 6)),
        },
        false,
    );
    assert!(center.update_view(&mut app, now));
    assert_eq!(
        app.operation_display
            .foreground(Screen::Dashboard)
            .unwrap()
            .units,
        Some((3, 6))
    );

    center.observe(
        key,
        "Inspect kernel",
        Screen::Kernel,
        State::Succeeded,
        false,
    );
    center.notice(
        "Compare files".into(),
        OperationOutcome::Failed("permission denied".into()),
    );
    assert!(center.update_view(&mut app, now));
    assert!(app.operation_display.active.is_empty());
    assert_eq!(app.operation_display.recent.len(), 2);
    assert_eq!(
        app.operation_display.notice.as_ref().unwrap().outcome,
        OperationOutcome::Succeeded
    );

    assert!(center.update_view(&mut app, now + Duration::from_secs(6)));
    assert_eq!(
        app.operation_display.notice.as_ref().unwrap().outcome,
        OperationOutcome::Failed("permission denied".into())
    );
    assert!(center.update_view(&mut app, now + Duration::from_secs(12)));
    assert!(app.operation_display.notice.is_none());
}

#[test]
fn a_disappearing_request_is_not_reported_as_success() {
    let mut app = App::new(16, 8_192);
    let mut center = OperationCenter::default();
    let now = Instant::now();
    center.observe(
        Key::Workspace("Search"),
        "Search",
        Screen::Dashboard,
        State::Active {
            stage: "Searching",
            units: Some((10, 0)),
        },
        false,
    );
    assert!(center.update_view(&mut app, now));
    assert_eq!(app.operation_display.active[0].units, None);
    assert!(center.update_view(&mut app, now));
    assert!(app.operation_display.active.is_empty());
    assert!(app.operation_display.recent.is_empty());
}

#[test]
fn daemon_history_is_silent_and_running_jobs_use_reported_units() {
    let mut app = App::new(16, 8_192);
    let mut center = OperationCenter::default();
    let now = Instant::now();
    app.daemon.status = ClientReplicaStatus::Current;
    app.daemon.instance_id = Some(yoctui_model::DaemonModelInstanceId([1; 16]));
    app.daemon.jobs.push(ClientDaemonJobSummary {
        id: 1,
        kind: ClientDaemonJobKind::Utility,
        label: "Previous utility".into(),
        lifecycle: ClientDaemonLifecycle::Exited,
        progress_current: None,
        progress_total: None,
        exit_code: Some(0),
    });
    center.observe_jobs(&app);
    assert!(!center.update_view(&mut app, now));

    app.daemon.sequence += 1;
    app.daemon.jobs.push(ClientDaemonJobSummary {
        id: 2,
        kind: ClientDaemonJobKind::Utility,
        label: "Current utility".into(),
        lifecycle: ClientDaemonLifecycle::Running,
        progress_current: Some(17),
        progress_total: Some(45),
        exit_code: None,
    });
    center.observe_jobs(&app);
    assert!(center.update_view(&mut app, now));
    assert_eq!(app.operation_display.active[0].units, Some((17, 45)));
    center.observe_jobs(&app);
    assert!(
        !center.update_view(&mut app, now),
        "unchanged daemon replica must preserve progress"
    );

    app.daemon.sequence += 1;
    app.daemon.jobs[1].lifecycle = ClientDaemonLifecycle::Exited;
    app.daemon.jobs[1].exit_code = Some(0);
    center.observe_jobs(&app);
    assert!(center.update_view(&mut app, now));
    assert_eq!(app.operation_display.recent.len(), 1);
    assert_eq!(app.operation_display.recent[0].label, "Current utility");
}
