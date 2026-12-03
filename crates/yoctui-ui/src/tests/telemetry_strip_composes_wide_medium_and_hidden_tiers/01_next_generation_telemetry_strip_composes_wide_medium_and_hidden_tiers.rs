use super::*;

#[test]
fn navigator_and_tasks_titles_render_once_after_resize() {
    let mut app = App::new(10, 1_000);
    app.screen = Screen::Tasks;
    app.focus = FocusTarget::Navigator;

    let mut navigator_terminal = Terminal::new(TestBackend::new(30, 55)).unwrap();
    navigator_terminal
        .draw(|frame| navigator(frame, &app, frame.area(), None))
        .unwrap();
    navigator_terminal.backend_mut().resize(28, 50);
    navigator_terminal.autoresize().unwrap();
    navigator_terminal
        .draw(|frame| navigator(frame, &app, frame.area(), None))
        .unwrap();
    let navigator_lines = navigator_terminal
        .backend()
        .buffer()
        .content
        .chunks(28)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .collect::<Vec<_>>();
    for group in [
        "▾ OVERVIEW",
        "▾ CONTENT",
        "▾ BUILD",
        "▾ VALIDATE",
        "▾ TOOLS",
    ] {
        assert_eq!(
            navigator_lines
                .iter()
                .filter(|line| line.contains(group))
                .count(),
            1,
            "group {group:?} was duplicated after resize: {navigator_lines:#?}"
        );
    }
    for destination in ["Dashboard", "Layers", "Tasks"] {
        assert_eq!(
            navigator_lines
                .iter()
                .filter(|line| line.contains(destination))
                .count(),
            1,
            "destination {destination:?} was duplicated after resize: {navigator_lines:#?}"
        );
    }

    app.focus = FocusTarget::Workspace;
    let rows = app.visible_task_row_refs_at(UNIX_EPOCH);
    let mut task_terminal = Terminal::new(TestBackend::new(110, 18)).unwrap();
    task_terminal
        .draw(|frame| render_task_table(frame, &app, frame.area(), &rows, UNIX_EPOCH))
        .unwrap();
    task_terminal.backend_mut().resize(120, 20);
    task_terminal.autoresize().unwrap();
    task_terminal
        .draw(|frame| render_task_table(frame, &app, frame.area(), &rows, UNIX_EPOCH))
        .unwrap();
    let task_lines = task_terminal
        .backend()
        .buffer()
        .content
        .chunks(120)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>();
    assert_eq!(
        task_lines
            .iter()
            .filter(|line| line.contains("Tasks: not selected · All"))
            .count(),
        1,
        "Tasks title was duplicated after resize: {task_lines:#?}"
    );
}

#[test]
fn ux_telemetry_expanded_context_uses_exact_units_and_retained_valid_history() {
    let mut app = App::new(10, 1_000);
    app.screen = Screen::Tasks;
    app.focus = FocusTarget::Workspace;
    app.workspace_subfocus = yoctui_model::WorkspaceSubfocus::Context;
    app.zoomed_pane = Some(FocusTarget::Workspace);
    app.workspace.build_dir = Some("/work/构建/build".into());
    for sample in [
        yoctui_model::HostTelemetry {
            cpu_utilization_percent: Some(25),
            memory_total_bytes: Some(16 * 1024_u64.pow(3)),
            memory_available_bytes: Some(8 * 1024_u64.pow(3)),
            disk_total_bytes: Some(100 * 1024_u64.pow(3)),
            disk_available_bytes: Some(40 * 1024_u64.pow(3)),
            disk_read_bytes_per_second: Some(2_048),
            disk_write_bytes_per_second: Some(4_096),
            network_receive_bytes_per_second: Some(6_144),
            network_transmit_bytes_per_second: Some(8_192),
            ..yoctui_model::HostTelemetry::default()
        },
        yoctui_model::HostTelemetry {
            cpu_utilization_percent: Some(42),
            memory_total_bytes: Some(16 * 1024_u64.pow(3)),
            memory_available_bytes: Some(4 * 1024_u64.pow(3)),
            disk_total_bytes: Some(100 * 1024_u64.pow(3)),
            disk_available_bytes: Some(40 * 1024_u64.pow(3)),
            disk_read_bytes_per_second: None,
            disk_write_bytes_per_second: Some(0),
            network_receive_bytes_per_second: None,
            network_transmit_bytes_per_second: Some(16_384),
            ..yoctui_model::HostTelemetry::default()
        },
    ] {
        let _ = yoctui_model::update(&mut app, yoctui_model::Action::HostTelemetryUpdated(sample));
    }

    for (width, height) in [(160, 50), (100, 30), (80, 24)] {
        let output = rendered_text(&app, width, height);
        assert!(
            output.contains("ZOOM · Tasks · Workspace/Context"),
            "{output}"
        );
        assert!(output.contains("CPU 42%"), "{output}");
        assert!(output.contains("RAM 75%"), "{output}");
        assert!(output.contains("Disk read partial"), "{output}");
        assert!(!output.contains("Disk read 0 B/s"), "{output}");
        assert!(output.contains("Disk write 0 B/s"), "{output}");
        assert!(output.contains("Network RX partial"), "{output}");
        assert!(output.contains("Network TX 16384 B/s"), "{output}");
        assert!(!output.contains('\u{fffd}'), "{output}");
    }

    let wide = rendered_text(&app, 160, 50);
    assert!(wide.contains("BUILD FS  60%"), "{wide}");
    assert!(wide.chars().any(|character| "▁▂▃▄▅▆▇█".contains(character)));
}

#[test]
fn ux_telemetry_expanded_context_handles_empty_partial_large_and_no_color_inputs() {
    let mut app = App::new(10, 1_000);
    app.screen = Screen::Tasks;
    app.focus = FocusTarget::Workspace;
    app.workspace_subfocus = yoctui_model::WorkspaceSubfocus::Context;
    app.zoomed_pane = Some(FocusTarget::Workspace);
    app.color_enabled = false;
    app.reduced_motion = true;

    let empty = rendered_text(&app, 160, 50);
    for label in [
        "CPU unavailable",
        "RAM unavailable",
        "Disk read unavailable",
        "Disk write unavailable",
        "Network RX unavailable",
        "Network TX unavailable",
    ] {
        assert!(empty.contains(label), "missing {label}: {empty}");
    }
    assert!(!empty.contains("0 B/s"), "{empty}");

    app.host_telemetry.disk_write_bytes_per_second = Some(u64::MAX);
    app.host_telemetry_history
        .disk_write_bytes_per_second
        .extend(0..10_000);
    app.workspace.build_dir = Some("/非常に/長い/構建目录/".repeat(200).into());
    app.host_telemetry.disk_total_bytes = Some(u64::MAX);
    app.host_telemetry.disk_available_bytes = Some(1);
    for (width, height) in [(200, 60), (80, 24)] {
        let output = rendered_text(&app, width, height);
        assert!(output.contains("18446744073709551615 B/s"), "{output}");
        assert!(!output.contains('\u{fffd}'), "{output}");
    }
}
