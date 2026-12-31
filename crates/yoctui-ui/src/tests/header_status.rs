use super::*;

fn row(buffer: &ratatui::buffer::Buffer, width: u16, y: u16) -> String {
    let start = usize::from(y) * usize::from(width);
    buffer.content[start..start + usize::from(width)]
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

#[test]
fn header_status_places_local_clock_message_and_health_above_shortcut_only_footer() {
    let now = UNIX_EPOCH + Duration::from_secs(3_661);
    let mut app = App::new(32, 8_192);
    app.notification = Some("Daemon accepted workspace scan".into());
    let mut terminal = Terminal::new(TestBackend::new(140, 32)).unwrap();
    terminal.draw(|frame| render_at(frame, &app, now)).unwrap();
    let buffer = terminal.backend().buffer();
    let identity = row(buffer, 140, 1);
    let message = row(buffer, 140, 2);
    let footer = row(buffer, 140, 30);
    assert!(identity.contains(&clock_label(now)), "{identity}");
    assert!(!identity.contains("UTC"), "{identity}");
    assert!(
        message.contains("Daemon accepted workspace scan"),
        "{message}"
    );
    let status_start = usize::from(2_u16 * 140);
    assert!(
        buffer.content[status_start..status_start + 140]
            .iter()
            .any(|cell| cell.modifier.contains(Modifier::BOLD))
    );
    assert!(footer.contains("F1 Help"), "{footer}");
    assert!(!footer.contains("Daemon accepted"), "{footer}");
    assert!(!footer.contains("Local "), "{footer}");

    app.notification = None;
    terminal.draw(|frame| render_at(frame, &app, now)).unwrap();
    let buffer = terminal.backend().buffer();
    let status = row(buffer, 140, 2);
    assert!(status.contains("Daemon: ✕ Disconnected"), "{status}");
    assert!(status.contains("BitBake: – Unavailable"), "{status}");
    assert!(status.find("Daemon:") < status.find("BitBake:"), "{status}");
}

#[test]
fn header_status_uses_braille_for_waiting_daemon_activity() {
    let mut app = App::new(32, 8_192);
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.daemon.bitbake = yoctui_model::ClientDaemonLifecycle::Connecting;
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
    terminal
        .draw(|frame| render_at(frame, &app, UNIX_EPOCH))
        .unwrap();
    let status = row(terminal.backend().buffer(), 120, 2);
    let status = status.trim_matches([' ', '│']);
    assert!(
        throbber_widgets_tui::BRAILLE_EIGHT_DOUBLE
            .symbols
            .iter()
            .any(|symbol| status.contains(symbol)),
        "{status}"
    );
    assert!(status.contains("BitBake connecting"), "{status}");
}

#[test]
fn header_status_local_clock_has_no_seconds_or_utc_label() {
    let label = clock_label(SystemTime::now());
    assert!(label.starts_with("Local "), "{label}");
    assert_eq!(label.matches(':').count(), 1, "{label}");
    assert!(!label.contains("UTC"), "{label}");
}

#[test]
fn pending_recipe_metadata_is_distinct_from_empty_and_failed() {
    use yoctui_model::ClientMetadataStatus as Metadata;

    let mut app = App::new(32, 8192);
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.screen = Screen::Recipes;
    app.focus = FocusTarget::Workspace;
    for (stage, message) in [
        (Metadata::Connecting, "Connecting to BitBake"),
        (Metadata::Loading, "Loading recipes"),
        (Metadata::Ready, "No recipes supplied"),
        (
            Metadata::Failed("BitBake metadata probe timed out".into()),
            "BitBake metadata probe timed out",
        ),
    ] {
        app.daemon.metadata = stage;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| package_render::recipes(frame, &app, frame.area()))
            .unwrap();
        let output: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(output.contains(message), "{message}: {output}");
        if app.daemon.metadata != Metadata::Ready {
            assert!(!output.contains("No recipes supplied"), "{output}");
        }
        if matches!(app.daemon.metadata, Metadata::Failed(_)) {
            assert!(output.contains("retry verification"), "{output}");
        }
    }

    app.daemon.metadata = Metadata::Loading;
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| render_at(frame, &app, UNIX_EPOCH))
        .unwrap();
    let status = row(terminal.backend().buffer(), 80, 2);
    assert!(status.contains("Loading recipes"), "{status}");
    assert!(status.contains("Connected/Local"));
    assert!(!status.contains('%'), "{status}");
}

#[test]
fn help_scroll_reaches_the_last_shortcut_when_identity_wraps() {
    let mut app = App::new(32, 8192);
    app.screen = Screen::Help;
    app.build.target = Some("target".repeat(60));
    app.help_visible_rows = 22;
    app.help_extra_rows = crate::help_workspace_extra_rows(&app, 80, 24);
    assert!(app.help_extra_rows > 0);
    update(&mut app, Action::ScrollHelp { delta: isize::MAX });
    let last = yoctui_model::global_operator_action_definitions()
        .into_iter()
        .rfind(|action| action.shortcut != "none")
        .unwrap();
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| crate::maintenance_dialog_render::help(frame, &app, frame.area()))
        .unwrap();
    assert!(row(terminal.backend().buffer(), 80, 22).contains(last.label));
    update(&mut app, Action::ScrollHelp { delta: -1 });
    terminal
        .draw(|frame| crate::maintenance_dialog_render::help(frame, &app, frame.area()))
        .unwrap();
    assert!(!row(terminal.backend().buffer(), 80, 22).contains(last.label));
}

#[test]
fn terminal_tree_footer_follows_the_focused_pane() {
    let mut app = App::new(32, 8192);
    app.screen = Screen::TerminalSessions;
    app.terminal.browser_open = true;
    app.focus = FocusTarget::Navigator;
    let navigator = crate::footer::footer_rail_shortcuts(&app, 120);
    assert!(navigator.contains("Tab Focus"), "{navigator}");
    assert!(!navigator.contains("Up/Down sessions"), "{navigator}");
    app.focus = FocusTarget::Workspace;
    let tree = crate::footer::footer_rail_shortcuts(&app, 120);
    assert!(
        tree.contains("Up/Down sessions") && tree.contains("Enter open"),
        "{tree}"
    );
}

#[test]
fn short_terminals_keep_target_notice_and_shortcuts_on_distinct_rows() {
    let mut app = App::new(32, 8192);
    app.build.target = Some("petalinux-image-minimal".into());
    app.build.total = Some(6107);
    app.build.completed = 6107;
    app.operation_display.notice = Some(yoctui_model::OperationNotice {
        label: "Kernel inspection".into(),
        outcome: yoctui_model::OperationOutcome::Failed("provider unavailable".into()),
    });
    for (width, height) in [(80, 24), (100, 30), (132, 31)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render_at(frame, &app, literal_now()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let target = row(buffer, width, 3);
        let notice = row(buffer, width, height - 2);
        let keys = row(buffer, width, height - 1);
        for text in ["petalinux-image-minimal", "6107/6107", "Workers:"] {
            assert!(target.contains(text), "{target}");
        }
        for text in [
            "Operation failed",
            "Kernel inspection",
            "provider unavailable",
        ] {
            assert!(notice.contains(text), "{notice}");
        }
        assert!(keys.contains("F12 Menu"), "{keys}");
    }
}

#[test]
fn images_show_scan_state_until_inventory_is_ready() {
    use yoctui_model::ClientMetadataStatus as Metadata;
    let mut app = App::new(32, 8192);
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.screen = Screen::Images;
    for (stage, expected) in [
        (Metadata::Connecting, "Loading recipes"),
        (Metadata::Loading, "Loading recipes"),
        (Metadata::Failed("timeout".into()), "Recipe scan failed"),
        (Metadata::Ready, "Select image (0)"),
    ] {
        app.daemon.metadata = stage;
        let mut terminal = Terminal::new(TestBackend::new(160, 48)).unwrap();
        terminal
            .draw(|frame| render_at(frame, &app, UNIX_EPOCH))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(text.contains(expected), "{text}");
        if !matches!(app.daemon.metadata, Metadata::Failed(_)) {
            assert!(!text.contains("BitBake: – Disconnected"), "{text}");
        }
    }
}
