use super::*;

fn pdf() -> HardwareDocument {
    HardwareDocument {
        path: "/data/board/Board Guide.PDF".into(),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    }
}

#[test]
fn hardware_pdf_library_open_and_edit_always_use_the_desktop_without_taking_focus() {
    for capability in [
        HardwareGraphicsCapability::Unknown,
        HardwareGraphicsCapability::Unavailable,
        HardwareGraphicsCapability::Octants,
        HardwareGraphicsCapability::Sixel,
    ] {
        let mut app = App::new(16, 8192);
        app.screen = Screen::Hardware;
        app.focus = FocusTarget::Workspace;
        app.hardware.graphics_capability = capability;
        app.hardware.documents = vec![
            HardwareDocument {
                path: "/tmp/first.txt".into(),
                category: HardwareCategory::Board,
                kind: HardwareDocumentKind::Text,
            },
            pdf(),
        ];
        app.hardware.selection = 1;
        for action in [HardwareAction::OpenSelected, HardwareAction::EditSelected] {
            assert_eq!(
                update(&mut app, Action::Hardware(action)),
                Some(Effect::Hardware(HardwareEffect::OpenDesktop {
                    document: pdf(),
                    root: None
                }))
            );
            assert_eq!(app.focus, FocusTarget::Workspace);
            assert_eq!(app.hardware.selection, 1);
            assert!(app.hardware.viewer.is_none());
            assert!(app.active_dialog().is_none());
        }
    }
}

#[test]
fn hardware_pdf_project_keeps_root_and_selection_even_when_the_reader_fails() {
    let mut app = App::new(16, 8192);
    let root = PathBuf::from("/data/board");
    app.hardware.projects.visible = true;
    app.hardware.projects.project = Some(HardwareProject {
        name: "board".into(),
        root: root.clone(),
        progress: [0; 6],
    });
    app.hardware.projects.entries.push(HardwareProjectEntry {
        name: pdf().name(),
        path: pdf().path,
        is_directory: false,
        size: 128,
        kind: Some(HardwareDocumentKind::Pdf),
    });
    for action in [
        HardwareAction::Project(HardwareProjectAction::Open),
        HardwareAction::EditSelected,
    ] {
        assert_eq!(
            update(&mut app, Action::Hardware(action)),
            Some(Effect::Hardware(HardwareEffect::OpenDesktop {
                document: HardwareDocument {
                    category: HardwareCategory::Other,
                    ..pdf()
                },
                root: Some(root.clone()),
            }))
        );
        assert!(
            update(
                &mut app,
                Action::Hardware(HardwareAction::DesktopOpened {
                    path: pdf().path,
                    result: Err("No desktop".into()),
                })
            )
            .is_none()
        );
        let error = app.notification.as_deref().unwrap();
        assert!(error.contains("No desktop"));
        assert!(notification_requires_acknowledgement(error));
        assert!(app.hardware.viewer.is_none());
        assert!(app.hardware.projects.visible);
        assert_eq!(
            app.hardware.projects.entries[app.hardware.projects.selection].path,
            pdf().path
        );
    }
}

#[test]
fn hardware_pdf_schematic_export_reuses_project_root_and_ignores_stale_results() {
    let mut app = App::new(16, 8192);
    let root = PathBuf::from("/data/board");
    let source = HardwareDocument {
        path: pdf().path.with_extension("SchDoc"),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Altium,
    };
    viewer::open(&mut app, source, Some(root.clone())).unwrap();
    let export = |generation| {
        Action::Hardware(HardwareAction::SchematicExport {
            generation,
            path: pdf().path,
        })
    };
    assert!(update(&mut app, export(99)).is_none());
    assert!(app.hardware.viewer.is_some());
    assert_eq!(
        update(&mut app, export(1)),
        Some(Effect::Hardware(HardwareEffect::OpenDesktop {
            document: pdf(),
            root: Some(root),
        }))
    );
    assert!(app.hardware.viewer.is_none());
    assert!(app.hardware.project_view_root.is_none());
    assert!(update(&mut app, export(1)).is_none());
}

#[test]
fn hardware_yazi_preview_preserves_document_and_rejects_non_images() {
    let mut app = App::new(16, 8192);
    app.screen = Screen::Hardware;
    app.focus = FocusTarget::Workspace;
    for (ext, kind) in [
        ("PDF", HardwareDocumentKind::Pdf),
        ("png", HardwareDocumentKind::Raster),
        ("svg", HardwareDocumentKind::Svg),
        ("txt", HardwareDocumentKind::Text),
    ] {
        let doc = HardwareDocument {
            path: format!("/data/board/Board Guide.{ext}").into(),
            kind,
            ..pdf()
        };
        app.hardware.documents = vec![doc.clone()];
        let effect = update(&mut app, Action::Hardware(HardwareAction::PreviewInYazi));
        if kind == HardwareDocumentKind::Text {
            assert!(effect.is_none());
        } else {
            assert_eq!(
                effect,
                Some(Effect::Hardware(HardwareEffect::PreviewInYazi {
                    document: doc,
                    root: None
                }))
            );
        }
        assert!(app.hardware.viewer.is_none());
        assert_eq!(app.focus, FocusTarget::Workspace);
    }
}
