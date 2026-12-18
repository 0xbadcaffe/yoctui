use super::*;

#[test]
fn concept_chrome_and_pane_mouse_boundaries_agree_across_resize() {
    let mut app = yoctui_model::App::new(16, 4096);
    for screen in [
        Screen::Tasks,
        Screen::Errors,
        Screen::Images,
        Screen::TerminalSessions,
        Screen::Recipes,
    ] {
        app.screen = screen;
        for (width, height) in [(150, 50), (160, 50), (180, 55), (200, 60), (160, 48)] {
            let [header, footer] = workbench_chrome_heights(&app, width, height);
            assert_eq!([header, footer], [5, 3]);
            let widths = workbench_pane_widths(&app, width, height);
            assert_eq!(widths.iter().sum::<u16>(), width);
            let shell = super::super::mouse::workbench_shell(&app, width, height).unwrap();
            assert_eq!(shell.y, header);
            assert_eq!(shell.bottom(), height - footer);
            for (column, target) in [
                (0, FocusTarget::Navigator),
                (widths[0], FocusTarget::Workspace),
                (
                    width - 1,
                    if widths[2] == 0 {
                        FocusTarget::Workspace
                    } else {
                        FocusTarget::Inspector
                    },
                ),
            ] {
                let mouse = MouseInput {
                    kind: MouseKind::Down,
                    column,
                    row: header,
                };
                let region =
                    super::super::mouse::workbench_mouse_region(mouse, &app, shell, height)
                        .unwrap();
                assert_eq!(region.target, target, "{screen:?} {width}x{height}");
            }
            for row in [header - 1, height - footer] {
                let mouse = MouseInput {
                    kind: MouseKind::Down,
                    column: width / 2,
                    row,
                };
                assert!(
                    super::super::mouse::workbench_mouse_region(mouse, &app, shell, height)
                        .is_none()
                );
            }
        }
    }
}

#[test]
fn workbench_tabs_follow_the_header_cells_and_respect_modals() {
    let mut app = yoctui_model::App::new(16, 4096);
    let tabs = workbench_tabs(&app, 160);
    let mut column = 1;
    for (screen, label) in tabs {
        let click = MouseInput {
            kind: MouseKind::Down,
            column,
            row: 0,
        };
        let expected = if screen == app.screen {
            Action::Focus(FocusTarget::Workspace)
        } else {
            Action::Open(screen)
        };
        assert_eq!(mouse_action_for_app(click, &app, 160, 50), Some(expected));
        assert_eq!(mouse_action_for_app(click, &app, 79, 24), None);
        assert_eq!(
            mouse_action_for_app(
                MouseInput {
                    column: column + label.len() as u16,
                    ..click
                },
                &app,
                160,
                50
            ),
            None
        );
        column += label.len() as u16 + 1;
    }
    for width in [80, 100, 160] {
        let click = MouseInput {
            kind: MouseKind::Down,
            column: width - 2 - workbench_header_meter_width(width),
            row: 0,
        };
        assert_eq!(
            mouse_action_for_app(click, &app, width, 24),
            Some(Action::OpenNavigateMenu)
        );
    }
    app.command_palette_open = true;
    assert_eq!(
        mouse_action_for_app(
            MouseInput {
                kind: MouseKind::Down,
                column: 15,
                row: 0
            },
            &app,
            160,
            50
        ),
        None
    );
}
