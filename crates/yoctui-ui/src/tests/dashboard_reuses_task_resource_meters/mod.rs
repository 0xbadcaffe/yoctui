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
            let meters: String = (1..width - 1).map(|x| buffer[(x, 0)].symbol()).collect();
            let full: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            assert!(status.contains("BitBake connecting"), "{status}");
            assert!(
                status.find("Daemon:") < status.find("BitBake connecting"),
                "{status}"
            );
            let [rx, tx] = if width <= 100 {
                ["RX 2.0KiB/s", "TX 1.0KiB/s"]
            } else {
                ["RX 2.0 KiB/s", "TX 1.0 KiB/s"]
            };
            for expected in ["CPU 72%", "RAM 41%", "DISK 60%", rx, tx] {
                assert!(
                    meters.contains(expected),
                    "{screen:?} {width}x{height}: {meters}"
                );
                assert_eq!(full.matches(expected).count(), 1);
            }
            let disk = meters
                .split_once("DISK 60%")
                .unwrap()
                .1
                .split_once("RX")
                .unwrap()
                .0;
            assert!(disk.contains('⢰'), "{meters}");
            assert_eq!(
                meters
                    .chars()
                    .filter(|ch| ('\u{2801}'..='\u{28ff}').contains(ch))
                    .count(),
                5,
                "{meters}"
            );
            let meter_cells = &buffer.content[..width as usize];
            for label in ["CPU", "RAM", "DISK", "RX", "TX"] {
                let cells = meter_cells
                    .windows(label.len())
                    .find(|cells| {
                        cells.iter().map(|cell| cell.symbol()).collect::<String>() == label
                    })
                    .expect("meter label on the top row");
                assert!(
                    cells
                        .iter()
                        .all(|cell| cell.fg == Color::White
                            && cell.modifier.contains(Modifier::BOLD))
                );
            }
            assert_eq!(buffer[(width - 2, 4)].symbol(), "─");
        }
    }
}

#[test]
fn resource_meters_distinguish_missing_and_zero_in_unicode_and_ascii() {
    let mut app = App::new(10, 1024);
    let draw = |app: &App| {
        rendered_region_rows(
            yoctui_app::workbench_header_meter_width(184),
            1,
            |frame, area| {
                assert!(render_resource_meters(frame, app, area));
            },
        )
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
    for expected in ["CPU 0%", "RAM n/a", "DISK 0%", "RX 0 B/s", "TX n/a", "⢀"] {
        assert!(zero.contains(expected), "{zero}");
    }
    assert!(!zero.contains(['⣿', '⡇']), "{zero}");
    app.host_telemetry.cpu_utilization_percent = Some(50);
    app.host_telemetry.disk_available_bytes = Some(5);
    app.preferences.symbols = SymbolPreference::Ascii;
    app.color_enabled = false;
    let ascii = draw(&app);
    assert!(
        ascii.contains("CPU 50%") && ascii.contains("DISK 95% !") && ascii.contains('.'),
        "{ascii}"
    );
    let disk = ascii
        .split_once("DISK")
        .unwrap()
        .1
        .split_once("RX")
        .unwrap()
        .0;
    assert!(disk.contains('#'), "{ascii}");
    assert!(
        !ascii
            .chars()
            .any(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch)),
        "{ascii}"
    );
}

#[test]
fn header_braille_meters_plot_two_independent_samples_in_each_cell() {
    let mut app = App::new(10, 1024);
    app.host_telemetry.cpu_utilization_percent = Some(75);
    app.host_telemetry_history.cpu_percent.extend([25, 75]);
    let draw = |app: &App| {
        rendered_region_rows(92, 1, |frame, area| {
            assert!(render_resource_meters(frame, app, area));
        })
        .concat()
    };
    let rising = draw(&app);
    assert!(
        rising.contains("CPU 75%") && rising.contains('⣰'),
        "{rising}"
    );
    app.host_telemetry_history.cpu_percent[0] = 75;
    let level = draw(&app);
    assert!(level.contains("CPU 75%") && level.contains('⣶'), "{level}");
}

#[test]
fn block_meter_never_overreports_completion_or_overflows_the_track() {
    let bar = |value, maximum| {
        Line::from(crate::level_bar::level_bar(
            6,
            value,
            maximum,
            true,
            Style::default(),
            Style::default(),
        ))
        .to_string()
    };
    assert_eq!(bar(0, 0), "░░░░░░");
    assert_eq!(bar(1, 100), "▇░░░░░");
    assert_eq!(bar(50, 100), "▇▇▇░░░");
    assert_eq!(bar(u64::MAX - 1, u64::MAX), "▇▇▇▓▇░");
    assert_eq!(bar(100, 100), "▇▇▇▓▇▇");
    assert_eq!(bar(102, 100), "▇▇▇▓▇▇");
    let mut app = App::new(10, 1024);
    app.host_telemetry.cpu_utilization_percent = Some(50);
    app.host_telemetry.memory_total_bytes = Some(100);
    app.host_telemetry.memory_available_bytes = Some(50);
    let header = rendered_region_rows(100, 1, |frame, area| {
        assert!(render_resource_meters(frame, &app, area));
    })
    .concat();
    let history = header.split("DISK").next().unwrap();
    assert!(
        history.contains("CPU 50%") && history.contains("RAM 50%"),
        "{header}"
    );
    assert!(!history.contains(['▇', '▓', '░']), "{header}");
}
