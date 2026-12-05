use super::*;

fn detail_app(operations: Vec<yoctui_model::VariableOperation>) -> App {
    let mut app = App::new(32, 8192);
    app.screen = Screen::Configuration;
    app.focus = FocusTarget::Workspace;
    app.workspace
        .variables
        .insert("MACHINE".into(), "qemuarm".into());
    let identity = yoctui_model::VariableIdentity {
        name: "MACHINE".into(),
        recipe: None,
    };
    app.variable_details.insert(
        identity.clone(),
        yoctui_model::VariableDetail {
            identity,
            effective_value: Some("qemuarm".into()),
            unexpanded_value: None,
            provenance: Some("conf/local.conf:12".into()),
            operations,
            active_overrides: Vec::new(),
        },
    );
    app
}

#[test]
fn demo_config_details_controls_and_exact_provenance_remain_visible_together() {
    let app = detail_app(vec![
        yoctui_model::VariableOperation {
            operation: "set".into(),
            file: Some("meta/conf/bitbake.conf".into()),
            line: Some(1),
            value: Some("qemux86-64".into()),
        },
        yoctui_model::VariableOperation {
            operation: "set".into(),
            file: Some("conf/local.conf".into()),
            line: Some(12),
            value: Some("qemuarm".into()),
        },
    ]);
    for (width, height) in [(100, 25), (110, 26), (160, 30), (200, 50)] {
        let output = rendered_text(&app, width, height);
        for expected in [
            "Alt+c effective: enabled",
            "Alt+u unexpanded: disabled",
            "conf/local.conf:12",
            "meta/conf/bitbake.conf:1",
            "Operations:",
        ] {
            assert!(
                output.contains(expected),
                "{width}x{height} lost {expected}: {output}"
            );
        }
    }
    let full = crate::config_render::config_inspector(&app).to_string();
    for expected in [
        "Variable: MACHINE",
        "Scope: global",
        "Effective value: qemuarm",
        "Unexpanded value: unavailable",
        "Active overrides: none reported",
        "set @ conf/local.conf:12 = qemuarm",
    ] {
        assert!(full.contains(expected), "{full}");
    }
    assert_eq!(app.focus, FocusTarget::Workspace);
}

#[test]
fn demo_config_details_empty_operations_and_global_only_scope_are_truthful() {
    let app = detail_app(Vec::new());
    for (width, height) in [(110, 26), (160, 30), (200, 50)] {
        let output = rendered_text(&app, width, height);
        for expected in [
            "Unexpanded value: unavailable",
            "Operations: none reported",
            "s scope: global only",
            "Alt+c effective: enabled",
        ] {
            assert!(
                output.contains(expected),
                "{width}x{height} lost {expected}: {output}"
            );
        }
        assert!(!output.contains("s scope: enabled"), "{output}");
    }
}

#[test]
fn configuration_distinguishes_focus_values_and_provenance_with_or_without_color() {
    let mut app = detail_app(vec![yoctui_model::VariableOperation {
        operation: "set".into(),
        file: Some("meta/conf/bitbake.conf".into()),
        line: Some(12),
        value: Some("qemux86-64".into()),
    }]);
    for color_enabled in [true, false] {
        app.color_enabled = color_enabled;
        let palette = ThemePalette::for_app(&app);
        let mut terminal = Terminal::new(TestBackend::new(85, 24)).unwrap();
        terminal
            .draw(|frame| crate::config_render::config(frame, &app, frame.area()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let find = |text: &str| {
            (0..24)
                .find_map(|y| {
                    let line: String = (0..85).map(|x| buffer[(x, y)].symbol()).collect();
                    let byte = line.find(text)?;
                    let x = Line::from(&line[..byte]).width() as u16;
                    Some(&buffer[(x, y)])
                })
                .unwrap_or_else(|| panic!("missing {text}"))
        };
        let focused_border = find("╭ Effective configuration");
        let detail_border = find("╭ Selected variable");
        let variable = find("MACHINE");
        let value = find("qemuarm");
        let provenance = find("meta/conf/bitbake.conf:12");
        if color_enabled {
            assert_eq!(focused_border.fg, palette.focused_border);
            assert_eq!(detail_border.fg, palette.disabled);
            assert_eq!(variable.fg, palette.syntax_name);
            assert_eq!(value.fg, palette.syntax_value);
            assert_eq!(provenance.fg, palette.syntax_keyword);
            assert_eq!(value.bg, palette.selection_background);
        } else {
            assert!(
                buffer
                    .content
                    .iter()
                    .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
            );
            assert!(focused_border.modifier.contains(Modifier::BOLD));
            assert!(!detail_border.modifier.contains(Modifier::BOLD));
            assert!(value.modifier.contains(Modifier::REVERSED));
            assert!(provenance.modifier.contains(Modifier::UNDERLINED));
        }
    }
}

#[test]
fn configuration_editor_highlights_quoted_hashes_and_preserves_utf8_cursor() {
    let app = detail_app(Vec::new());
    let raw = r##"value = "café \"#tag\"" # note"##;
    let mut editor = yoctui_model::PopupEditor::new(raw.into());
    editor.cursor = raw.find("\\\"").unwrap() + 1;
    let mut terminal = Terminal::new(TestBackend::new(95, 24)).unwrap();
    terminal
        .draw(|frame| {
            crate::toml_popup_editor(
                frame,
                &app,
                frame.area(),
                "Configuration.toml",
                &editor,
                None,
            )
        })
        .unwrap();
    let by_hash: Vec<_> = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .filter(|cell| cell.symbol() == "#")
        .collect();
    let palette = ThemePalette::for_app(&app);
    assert_eq!(
        by_hash.iter().map(|cell| cell.fg).collect::<Vec<_>>(),
        [palette.syntax_value, palette.syntax_comment]
    );
    assert!(
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .any(|cell| cell.symbol() == "▏" && cell.bg == palette.selection_background)
    );
}
