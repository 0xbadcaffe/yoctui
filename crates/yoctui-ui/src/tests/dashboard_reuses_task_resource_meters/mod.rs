use super::*;

#[test]
fn shared_header_resource_meters_are_visible_once_across_workspaces_and_sizes() {
    let mut app = App::new(10, 1024);
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.daemon.bitbake = yoctui_model::ClientDaemonLifecycle::Connecting;
    app.host_telemetry.cpu_utilization_percent = Some(72);
    app.host_telemetry.memory_total_bytes = Some(1_000);
    app.host_telemetry.memory_available_bytes = Some(590);
    app.workspace.build_dir = Some("/workspace/build".into());
    app.host_telemetry.disk_total_bytes = Some(1_000);
    app.host_telemetry.disk_available_bytes = Some(400);
    app.host_telemetry.network_receive_bytes_per_second = Some(2048);
    app.host_telemetry.network_transmit_bytes_per_second = Some(1024);
    for screen in [
        Screen::Dashboard,
        Screen::Tasks,
        Screen::Layers,
        Screen::TerminalSessions,
        Screen::Help,
    ] {
        app.screen = screen;
        for (width, height) in [(80, 24), (100, 30), (160, 50), (240, 80)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| render(frame, &app)).unwrap();
            let buffer = terminal.backend().buffer();
            let status: String = (1..width - 1).map(|x| buffer[(x, 2)].symbol()).collect();
            let full: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            assert!(status.contains("BitBake connecting"), "{status}");
            assert!(
                status.find("BitBake connecting") < status.find("CPU"),
                "{status}"
            );
            for expected in [
                "CPU 72%",
                "RAM 41%",
                "DISK 60%",
                "RX 2.0 KiB/s",
                "TX 1.0 KiB/s",
            ] {
                assert!(
                    status.contains(expected),
                    "{screen:?} {width}x{height}: {status}"
                );
                assert_eq!(full.matches(expected).count(), 1);
            }
            let disk = status
                .split_once("DISK 60%")
                .unwrap()
                .1
                .split_once("RX")
                .unwrap()
                .0;
            assert!(disk.contains(['⣿', '⡇']), "{status}");
            if width >= 100 {
                assert!(status.contains('⠂'), "{status}");
            }
            assert_eq!(buffer[(width - 2, 4)].symbol(), "─");
        }
    }
}

#[test]
fn resource_meters_distinguish_missing_and_zero_in_unicode_and_ascii() {
    let mut app = App::new(10, 1024);
    let draw = |app: &App| {
        rendered_region_rows(RESOURCE_METERS_MAX_WIDTH, 1, |frame, area| {
            assert!(render_resource_meters(frame, app, area));
        })
        .concat()
    };
    let unknown = draw(&app);
    for label in ["CPU", "RAM", "DISK", "RX", "TX"] {
        assert!(unknown.contains(&format!("{label} n/a")), "{unknown}");
    }
    app.host_telemetry.cpu_utilization_percent = Some(0);
    app.host_telemetry.memory_total_bytes = Some(100);
    app.host_telemetry.memory_available_bytes = Some(101);
    app.host_telemetry.network_receive_bytes_per_second = Some(0);
    app.workspace.build_dir = Some("/workspace/build".into());
    app.host_telemetry.disk_total_bytes = Some(100);
    app.host_telemetry.disk_available_bytes = Some(101);
    assert!(draw(&app).contains("DISK n/a"));
    app.host_telemetry.disk_available_bytes = Some(100);
    let zero = draw(&app);
    for expected in ["CPU 0%", "RAM n/a", "DISK 0%", "RX 0 B/s", "TX n/a", "⠂"] {
        assert!(zero.contains(expected), "{zero}");
    }
    assert!(!zero.contains(['⣿', '⡇']), "{zero}");
    app.host_telemetry.cpu_utilization_percent = Some(50);
    app.host_telemetry.disk_available_bytes = Some(5);
    app.preferences.symbols = SymbolPreference::Ascii;
    app.color_enabled = false;
    let ascii = draw(&app);
    assert!(
        ascii.contains("CPU 50%") && ascii.contains("DISK 95% ! #") && ascii.contains('.'),
        "{ascii}"
    );
    assert!(
        !ascii
            .chars()
            .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch)),
        "{ascii}"
    );
}
