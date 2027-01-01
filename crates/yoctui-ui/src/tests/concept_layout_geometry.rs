use super::*;

#[test]
fn dashboard_concept_has_distinct_regions_and_resizes_without_mutation() {
    let app = concept_idle_dashboard_app();
    for (width, height) in [(150, 50), (160, 50), (180, 55), (200, 60)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render_at(frame, &app, literal_now()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let [nav, work, _] = yoctui_app::workbench_pane_widths(&app, width, height);
        for x in [0, nav + work] {
            assert_eq!(buffer[(x, 5)].symbol(), "╭");
        }
        let overview_y = if work >= 82 {
            assert_eq!(buffer[(nav, 5)].symbol(), "▄");
            17
        } else {
            5
        };
        assert_eq!(buffer[(nav, overview_y)].symbol(), "╭");
        let region_text = |x: u16, y: u16, w: u16, h: u16| {
            (y..y + h)
                .flat_map(|row| (x..x + w).map(move |col| buffer[(col, row)].symbol()))
                .collect::<String>()
        };
        assert!(region_text(nav, overview_y, work, 9).contains("Build Overview"));
        let rail = (work / 3).clamp(34, 54);
        assert!(region_text(nav, overview_y + 9, work - rail, 1).contains("Recent Builds"));
        assert!(region_text(nav + work - rail, overview_y + 9, rail, 1).contains("Quick Actions"));
        assert!(region_text(nav + work - rail, overview_y + 20, rail, 1).contains("Build cache"));
        let meter_width = yoctui_app::workbench_header_meter_width(width);
        let meters = region_text(width - meter_width - 1, 0, meter_width, 1);
        for metric in ["CPU 18%", "RAM 42%", "DISK 63%", "RX", "TX"] {
            assert!(meters.contains(metric), "{meters}");
        }
        assert!(
            meters
                .chars()
                .any(|ch| ('\u{2801}'..='\u{28ff}').contains(&ch)),
            "{meters}"
        );
        assert!(
            region_text(nav + work, 5, width - nav - work, height - 8)
                .contains("Project Inspector")
        );
        assert_eq!(app.screen, Screen::Dashboard);
    }
    let mut empty = App::new(16, 4096);
    empty.focus = FocusTarget::Workspace;
    let unavailable = rendered_text_at(&empty, 160, 50, literal_now());
    assert!(unavailable.contains("unavailable"));
    assert!(!unavailable.contains("CPU 0%"));
    empty.preferences.symbols = SymbolPreference::Ascii;
    let ascii = rendered_text_at(&empty, 160, 50, literal_now());
    assert!(
        !ascii
            .chars()
            .any(|ch| ('\u{2801}'..='\u{28ff}').contains(&ch))
    );
}

#[test]
fn concept_terminal_tree_stays_visible_across_resize() {
    let mut app = concept_terminal_sessions_app();
    app.terminal.browser_open = true;
    for (width, height) in [(150, 50), (160, 50), (200, 60)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render_at(frame, &app, literal_now()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let [nav, workspace, _] = yoctui_app::workbench_pane_widths(&app, width, height);
        let row = |y| {
            (nav..nav + workspace)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        };
        let text = (5..height - 3).map(row).collect::<String>();
        assert!(text.contains("session tree"), "{text}");
        assert!(text.contains("#1 shell"), "{text}");
        assert!(text.contains("#2 devshell"), "{text}");
        assert!(!text.contains("Prefix help"), "{text}");
        assert_eq!(app.pty_selection, 0);
    }
}

#[test]
fn retained_terminal_panes_never_claim_writer_access() {
    let mut app = concept_terminal_sessions_app();
    app.daemon.status = yoctui_model::ClientReplicaStatus::Stale;
    let output = rendered_text_at(&app, 160, 50, literal_now());
    assert!(output.contains("BuildShell · retained read-only"));
    assert!(!output.contains("BuildShell · writer"));
}

#[test]
fn task_log_sits_beside_a_wide_table_and_below_a_narrow_one() {
    let mut app = literal_reference_app();
    app.screen = Screen::Tasks;
    app.focus = FocusTarget::Workspace;
    let now = literal_now();
    let tasks = app.visible_task_row_refs_at(now);
    for (width, height) in [(160, 40), (138, 40), (88, 30)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| tasks_workspace(frame, &app, frame.area(), now, &tasks))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let row = |y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        };
        assert!(row(4).contains("▌ do_compile"), "{}", row(4));
        assert!(row(4).contains("▇▇▇▓▇▇▇▏░░ 72%"), "{}", row(4));
        if width == 160 {
            assert!(
                row(0).contains("Tasks:") && row(0).contains("Log Viewer"),
                "{}",
                row(0)
            );
            assert!(row(1).contains("do_compile (bash"), "{}", row(1));
        } else {
            assert!(!row(0).contains("Log Viewer"), "{}", row(0));
            let log_start = yoctui_app::task_workspace_panel_heights(height)[0];
            assert!(row(log_start).contains("Log Viewer"), "{}", row(log_start));
        }
    }
}
