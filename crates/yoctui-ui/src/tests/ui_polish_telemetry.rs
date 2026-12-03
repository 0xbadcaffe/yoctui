use super::*;
use yoctui_model::{
    BuildPerformanceSettings, BuildResourceTelemetry, ClientDaemonTelemetry, ClientReplicaStatus,
    PressureSample,
};

#[test]
fn performance_pressure_uses_observed_avg10_and_actual_configured_limits() {
    let mut app = App::new(32, 4096);
    app.daemon.status = ClientReplicaStatus::Current;
    app.preferences.build_performance = Some(BuildPerformanceSettings {
        cpu: 30_000,
        io: 30_000,
        memory: 30_000,
    });
    app.workspace
        .variables
        .insert("BB_PRESSURE_MAX_CPU".into(), "15000".into());
    app.daemon.telemetry = Some(ClientDaemonTelemetry {
        uptime_seconds: 10,
        active_jobs: 0,
        pty_sessions: 0,
        queue_depth: 0,
        pressure: Default::default(),
        memory_bytes: None,
        recovery: yoctui_model::DaemonRecoveryState::CleanStart,
        build_resources: Some(Box::new(BuildResourceTelemetry {
            cpu_pressure: Some(PressureSample {
                some_hundredths: 151,
                full_hundredths: None,
            }),
            io_pressure: Some(PressureSample {
                some_hundredths: 893,
                full_hundredths: Some(0),
            }),
            ..Default::default()
        })),
    });
    let report = app.build_performance_report();
    assert_eq!(report.pressure_warnings.len(), 1);
    let row = report.pressure_warnings[0];
    assert!(report.rows[row].contains("1.51%") && report.rows[row].contains("above 1.5% limit"));
    assert!(
        report
            .rows
            .iter()
            .any(|line| line.contains("8.93%") && line.contains("limit unavailable"))
    );
    assert!(report.rows.iter().any(|line| line == "Memory: unavailable"));
    for (width, height) in [(80, 24), (100, 30), (160, 48)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| crate::build_performance_render::workspace(frame, &app, frame.area()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let y = 4 + row as u16;
        let text: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
        assert!(text.contains("above 1.5% limit"), "{text}");
        assert_eq!(buffer[(1, y)].fg, ThemePalette::for_app(&app).warning);
    }
    let resources = app
        .daemon
        .telemetry
        .as_mut()
        .unwrap()
        .build_resources
        .as_mut()
        .unwrap();
    resources.active_profile = Some(BuildPerformanceSettings {
        cpu: 15_100,
        io: 900_000,
        memory: 15_000,
    });
    let report = app.build_performance_report();
    assert!(report.pressure_warnings.is_empty());
    assert!(
        report
            .rows
            .iter()
            .any(|line| line.contains("within 1.51% limit"))
    );
}
