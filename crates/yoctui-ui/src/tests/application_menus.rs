use super::*;

#[test]
fn application_menu_border_matches_centered_mouse_bounds() {
    let mut app = App::new(10, 1024);
    update(&mut app, Action::OpenApplicationMenu);
    for (width, height) in [(80, 24), (101, 31), (160, 50), (240, 80)] {
        let (left, top, menu_width, menu_height) =
            yoctui_app::application_menu_bounds(&app, width, height, app.active_menu_items().len())
                .unwrap();
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| render_at(frame, &app, literal_now()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let text = rendered_text(&app, width, height);
        assert!(text.contains("F12 Workspace"), "{text}");
        assert!(text.contains("F9 / Ctrl+P"), "{text}");
        assert_eq!(buffer[(left, top)].symbol(), "╔");
        assert_eq!(buffer[(left + menu_width - 1, top)].symbol(), "╗");
        assert_eq!(buffer[(left, top + menu_height - 1)].symbol(), "╚");
        assert_eq!(
            buffer[(left + menu_width - 1, top + menu_height - 1)].symbol(),
            "╝"
        );
    }
}

#[test]
fn every_application_menu_group_and_selected_action_is_visible_on_laptop_terminals() {
    let mut app = App::new(10, 1024);
    update(&mut app, Action::OpenApplicationMenu);
    for (width, height) in [(80, 24), (100, 30), (160, 50)] {
        for (index, group) in yoctui_model::ApplicationMenuGroup::ALL.iter().enumerate() {
            app.menu.group_selection = index;
            let count = app.active_menu_items().len();
            for selected in [0, count.saturating_sub(1)] {
                app.menu.item_selection = selected;
                let output = rendered_text(&app, width, height);
                for visible_group in yoctui_model::ApplicationMenuGroup::ALL {
                    assert!(
                        output.contains(visible_group.label()),
                        "missing {} at {width}x{height}: {output}",
                        visible_group.label()
                    );
                }
                if let Some(item) = app.selected_menu_item() {
                    assert!(
                        output.contains(item.label),
                        "{} / {} at {width}x{height}: {output}",
                        group.label(),
                        item.label
                    );
                }
                assert!(!output.contains('�'));
            }
        }
    }
}

#[test]
fn application_menu_uses_selected_theme_with_optional_color_respecting_override() {
    let mut app = App::new(10, 1024);
    update(&mut app, Action::OpenApplicationMenu);
    let (left, top, width, height) =
        yoctui_app::application_menu_bounds(&app, 160, 50, app.active_menu_items().len()).unwrap();
    let mut terminal = Terminal::new(TestBackend::new(160, 50)).unwrap();
    for theme in yoctui_model::THEMES {
        app.theme = theme;
        for menu_theme in [None, Some(Theme::VscodeLight)] {
            app.preferences.menu_theme = menu_theme;
            for color_enabled in [true, false] {
                app.color_enabled = color_enabled;
                terminal
                    .draw(|frame| render_at(frame, &app, literal_now()))
                    .unwrap();
                let buffer = terminal.backend().buffer();
                let palette = ThemePalette::for_theme(menu_theme.unwrap_or(theme), color_enabled);
                let corner = &buffer[(left, top)];
                assert_eq!(corner.fg, palette.focused_border);
                assert_eq!(corner.bg, palette.surface().bg.unwrap());
                let selected = &buffer[(left + 1, top + 3)];
                assert_eq!(selected.symbol(), ">");
                assert_eq!(selected.bg, palette.selection_background);
                assert_eq!(
                    selected.modifier.contains(Modifier::REVERSED),
                    palette.attribute_only
                );
                assert_eq!(
                    buffer[(left + width - 2, top + height - 2)].bg,
                    palette.surface().bg.unwrap()
                );
            }
        }
    }
}

#[test]
fn menu_detail_uses_only_spare_rows_and_shows_the_selected_reason() {
    let mut app = App::new(10, 1024);
    update(&mut app, Action::OpenApplicationMenu);
    let mut items = app.active_menu_items();
    items.truncate(1);
    items[0].disabled_reason =
        Some("The selected build does not have a configured source directory".into());
    let mut t = Terminal::new(TestBackend::new(160, 48)).unwrap();
    t.draw(|f| crate::menu_render::application_menu_overlay(f, &app, f.area(), &items))
        .unwrap();
    let rows = t
        .backend()
        .buffer()
        .content
        .chunks(160)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>();
    let (_, top, _, height) =
        yoctui_app::application_menu_bounds(&app, 160, 48, items.len()).unwrap();
    assert!(rows[usize::from(top + 3)].contains(items[0].label));
    let detail = &rows[usize::from(top + height - 8)..usize::from(top + height - 2)];
    assert!(detail.iter().any(|r| r.contains("Unavailable")));
    assert!(
        detail
            .iter()
            .any(|r| r.contains(items[0].disabled_reason.as_deref().unwrap()))
    );
}
