use super::*;

fn pdf() -> HardwareDocument {
    HardwareDocument {
        path: "/data/board/Board Guide.PDF".into(),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    }
}

#[test]
fn hardware_pdf_library_previews_without_opening_editor_or_desktop() {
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
            assert!(matches!(
                update(&mut app, Action::Hardware(action)),
                Some(Effect::Hardware(HardwareEffect::Load(request))) if request.document == pdf()
            ));
            assert!(app.hardware.viewer.as_ref().unwrap().fit_width);
            update(&mut app, Action::Hardware(HardwareAction::CloseViewer));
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
        assert!(matches!(
            update(&mut app, Action::Hardware(action)),
            Some(Effect::Hardware(HardwareEffect::LoadProject {root: ref project, request}))
                if project == &root && request.document.kind == HardwareDocumentKind::Pdf
        ));
        assert_eq!(
            update(&mut app, Action::Hardware(HardwareAction::OpenDesktop)),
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
        assert!(app.hardware.viewer.is_some());
        update(&mut app, Action::Hardware(HardwareAction::CloseViewer));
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
    assert!(matches!(
        update(&mut app, export(1)),
        Some(Effect::Hardware(HardwareEffect::LoadProject {root: ref project, request}))
            if project == &root && request.document == pdf()
    ));
    assert_eq!(app.hardware.project_view_root, Some(root));
    assert!(update(&mut app, export(1)).is_none());
}
