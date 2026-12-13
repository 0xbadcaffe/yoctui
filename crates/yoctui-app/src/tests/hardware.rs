use super::*;
use yoctui_model::{HardwareAction, HardwareCategory, HardwareDocument, HardwareDocumentKind};

#[test]
fn hardware_project_controls_trap_forms_and_keep_legacy_library_keys() {
    use yoctui_model::{HardwareProject, HardwareProjectAction as A, HardwareProjectForm};
    let mut app = hardware_app();
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('p')),
        Some(Action::Hardware(HardwareAction::Project(A::Toggle)))
    );
    app.hardware.projects.visible = true;
    app.focus = yoctui_model::FocusTarget::Workspace;
    assert!(!hardware_project_owns_input(&app, Input::Char('a'))); // No project yet.
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('n')),
        Some(Action::Hardware(HardwareAction::Project(A::NewName)))
    );
    app.hardware.projects.form = Some(HardwareProjectForm::Name {
        value: String::new(),
    });
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('p')),
        Some(Action::Hardware(HardwareAction::Project(A::EditName('p'))))
    );
    assert_eq!(hardware_workspace_action(&app, Input::Tab), None);
    app.hardware.projects.project = Some(HardwareProject {
        name: "board".into(),
        root: "/tmp/board".into(),
        progress: [0; 6],
    });
    app.hardware.projects.form = None;
    assert!(hardware_project_owns_input(&app, Input::Char('a')));
    app.hardware.projects.form = Some(HardwareProjectForm::Progress {
        values: [0; 6],
        stage: 0,
        digits: String::new(),
    });
    assert_eq!(
        hardware_workspace_action(&app, Input::Tab),
        Some(Action::Hardware(HardwareAction::Project(A::SelectStage {
            delta: 1
        })))
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('5')),
        Some(Action::Hardware(HardwareAction::Project(A::ProgressDigit(
            '5'
        ))))
    );
    assert_eq!(hardware_workspace_action(&app, Input::Char('p')), None);
    app.hardware.projects.form = None;
    app.hardware.projects.import_browser = Some(("/tmp".into(), Vec::new(), 0));
    assert_eq!(
        hardware_workspace_action(&app, Input::Enter),
        Some(Action::Hardware(HardwareAction::Project(A::ImportOpen)))
    );
    assert_eq!(hardware_workspace_action(&app, Input::Char('n')), None);
    app.hardware.projects.import_browser = None;
    let _ = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    app.focus = yoctui_model::FocusTarget::Navigator;
    assert!(hardware_project_owns_input(&app, Input::Esc));
    assert!(hardware_project_owns_input(&app, Input::Backspace));
    assert!(!hardware_project_owns_input(&app, Input::Enter));
}

fn hardware_app() -> App {
    let mut app = App::new(100, 100_000);
    app.screen = Screen::Hardware;
    app.hardware.documents.push(HardwareDocument {
        path: PathBuf::from("/tmp/board.pdf"),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    });
    app
}

#[test]
fn hardware_library_browser_and_viewer_have_typed_controls() {
    let mut app = hardware_app();
    assert_eq!(
        hardware_workspace_action(&app, Input::Right),
        Some(Action::Hardware(HardwareAction::SelectCategory {
            delta: 1
        }))
    );
    assert!(matches!(
        hardware_workspace_action(&app, Input::Char('a')),
        Some(Action::Hardware(HardwareAction::OpenBrowser { .. }))
    ));
    let _ = update(
        &mut app,
        Action::Hardware(HardwareAction::OpenBrowser {
            directory: PathBuf::from("/tmp"),
        }),
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Esc),
        Some(Action::Hardware(HardwareAction::CancelBrowser))
    );
    let _ = update(&mut app, Action::Hardware(HardwareAction::CancelBrowser));
    let _ = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('+')),
        Some(Action::Hardware(HardwareAction::Zoom { delta: 25 }))
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('=')),
        Some(Action::Hardware(HardwareAction::Zoom { delta: 25 }))
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('/')),
        Some(Action::Hardware(HardwareAction::BeginSearch))
    );
    assert_eq!(global_search_action(&app, Input::Char('/')), None);
    let _ = update(&mut app, Action::Hardware(HardwareAction::BeginSearch));
    assert!(workspace_text_input_active(&app));
    let _ = update(&mut app, Action::Hardware(HardwareAction::FinishSearch));
    app.focus = FocusTarget::Navigator;
    assert_eq!(
        global_search_action(&app, Input::Char('/')),
        Some(Action::OpenGlobalSearch)
    );
    app.focus = FocusTarget::Workspace;
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('v')),
        Some(Action::Hardware(HardwareAction::TogglePresentation))
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Backspace),
        Some(Action::Hardware(HardwareAction::CloseViewer))
    );
    assert_eq!(
        focus_action_for_app(&app, Input::Tab),
        Some(Action::CycleFocus { backwards: false })
    );
    assert_eq!(workbench_pane_widths(&app, 160, 50), [22, 138, 0]);
}

#[test]
fn hardware_remove_confirmation_traps_unrelated_input() {
    let mut app = hardware_app();
    let _ = update(&mut app, Action::Hardware(HardwareAction::BeginRemove));
    assert_eq!(hardware_workspace_action(&app, Input::Down), None);
    assert_eq!(
        hardware_workspace_action(&app, Input::Esc),
        Some(Action::Hardware(HardwareAction::CancelRemove))
    );
}

#[test]
fn hardware_pdf_mouse_wheel_selects_pages_instead_of_panning() {
    let mut app = hardware_app();
    app.focus = FocusTarget::Workspace;
    let _ = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    let _ = update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 3,
            preview: yoctui_model::HardwarePreview::Text {
                lines: vec!["page one".into()],
                limitation: None,
            },
            searchable_text: Vec::new(),
        }),
    );

    let wheel_down = mouse_action_for_app(
        MouseInput {
            kind: MouseKind::ScrollDown,
            column: 40,
            row: 12,
        },
        &app,
        160,
        50,
    );
    let wheel_up = mouse_action_for_app(
        MouseInput {
            kind: MouseKind::ScrollUp,
            column: 40,
            row: 12,
        },
        &app,
        160,
        50,
    );
    assert_eq!(
        wheel_down,
        Some(Action::Hardware(HardwareAction::ChangePage { delta: 1 }))
    );
    assert_eq!(
        wheel_up,
        Some(Action::Hardware(HardwareAction::ChangePage { delta: -1 }))
    );
}

#[test]
fn hardware_zoomed_pdf_wheel_pans_without_changing_page_and_fit_reset_is_explicit() {
    let mut app = hardware_app();
    app.focus = FocusTarget::Workspace;
    let _ = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('w')),
        Some(Action::Hardware(HardwareAction::FitWidth))
    );
    assert_eq!(
        hardware_workspace_action(&app, Input::Char('o')),
        Some(Action::Hardware(HardwareAction::OpenDesktop))
    );
    let _ = update(&mut app, Action::Hardware(HardwareAction::FitWidth));
    let wheel = mouse_action_for_app(
        MouseInput {
            kind: MouseKind::ScrollDown,
            column: 40,
            row: 12,
        },
        &app,
        160,
        50,
    );
    assert_eq!(
        wheel,
        Some(Action::Hardware(HardwareAction::Pan {
            horizontal: 0,
            vertical: 2
        }))
    );
    let _ = update(&mut app, Action::Hardware(HardwareAction::ResetZoom));
    assert!(!app.hardware.viewer.as_ref().unwrap().fit_width);
    let _ = update(
        &mut app,
        Action::Hardware(HardwareAction::Zoom { delta: 100 }),
    );
    assert_eq!(
        mouse_action_for_app(
            MouseInput {
                kind: MouseKind::ScrollDown,
                column: 40,
                row: 12
            },
            &app,
            160,
            50
        ),
        wheel
    );
}

#[test]
fn hardware_pdf_toolbar_buttons_are_mouse_clickable() {
    let mut app = hardware_app();
    app.focus = FocusTarget::Workspace;
    let _ = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    for (label, action) in [
        ("[-]", HardwareAction::Zoom { delta: -25 }),
        ("[+]", HardwareAction::Zoom { delta: 25 }),
        ("[0 Fit page]", HardwareAction::ResetZoom),
        ("[w Fit width]", HardwareAction::FitWidth),
        ("[o Desktop PDF]", HardwareAction::OpenDesktop),
        ("[PgUp Prev]", HardwareAction::ChangePage { delta: -1 }),
        ("[PgDn Next]", HardwareAction::ChangePage { delta: 1 }),
    ] {
        let column = 22 + crate::HARDWARE_VIEWER_TOOLBAR.find(label).unwrap() as u16 + 1;
        assert_eq!(
            mouse_action_for_app(
                MouseInput {
                    kind: MouseKind::Down,
                    column,
                    row: 45
                },
                &app,
                160,
                50
            ),
            Some(Action::Hardware(action)),
            "{label}"
        );
    }
}

#[test]
fn hardware_pdf_toggle_hitbox_follows_the_visible_label() {
    use yoctui_model::{HardwarePreview, HardwareRaster, HardwareRgb};
    let mut app = hardware_app();
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    let viewer = app.hardware.viewer.as_mut().unwrap();
    viewer.loading = false;
    viewer.preview = Some(HardwarePreview::Raster(
        HardwareRaster {
            width: 1,
            height: 1,
            pixels: vec![HardwareRgb {
                red: 0,
                green: 0,
                blue: 0,
            }],
        }
        .into(),
    ));
    let click = |app: &App, column| {
        mouse_action_for_app(
            MouseInput {
                kind: MouseKind::Down,
                column,
                row: 46,
            },
            app,
            160,
            50,
        )
    };
    let toggle = Action::Hardware(HardwareAction::TogglePresentation);
    assert_ne!(click(&app, 22), Some(toggle.clone()));
    app.hardware
        .viewer
        .as_mut()
        .unwrap()
        .searchable_text
        .push("readable text".into());
    for label in ["[v Read text]", "[v Original PDF]"] {
        assert_eq!(
            crate::hardware_pdf_toggle(app.hardware.viewer.as_ref().unwrap()),
            Some(label)
        );
        let end = 22 + label.len() as u16;
        assert_eq!(click(&app, 22), Some(toggle.clone()));
        assert_eq!(click(&app, end - 1), Some(toggle.clone()));
        assert_ne!(click(&app, end), Some(toggle.clone()));
        update(&mut app, toggle.clone());
    }
    update(&mut app, Action::Hardware(HardwareAction::BeginSearch));
    assert_ne!(click(&app, 22), Some(toggle));
}
