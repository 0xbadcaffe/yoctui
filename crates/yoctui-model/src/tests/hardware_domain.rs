use super::*;

fn document(name: &str, category: HardwareCategory) -> HardwareDocument {
    HardwareDocument {
        path: PathBuf::from(format!("/tmp/{name}.pdf")),
        category,
        kind: HardwareDocumentKind::Pdf,
    }
}

#[test]
fn hardware_catalog_categories_selection_and_persistence_are_bounded() {
    let mut app = App::new(100, 100_000);
    let board = document("board", HardwareCategory::Board);
    let sensor = document("sensor", HardwareCategory::Sensors);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![board.clone(), sensor.clone()])),
    );
    assert_eq!(app.hardware.selected_document(), Some(&board));
    update(
        &mut app,
        Action::Hardware(HardwareAction::SelectCategory { delta: 4 }),
    );
    assert_eq!(app.hardware.selected_document(), Some(&sensor));
    update(&mut app, Action::Hardware(HardwareAction::BeginRemove));
    assert_eq!(
        update(&mut app, Action::Hardware(HardwareAction::ConfirmRemove)),
        Some(Effect::Hardware(HardwareEffect::Persist(vec![board])))
    );
}

#[test]
fn hardware_viewer_rejects_stale_and_invalid_raster_results() {
    let mut app = App::new(100, 100_000);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![document(
            "board",
            HardwareCategory::Board,
        )])),
    );
    let effect = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert!(matches!(
        effect,
        Some(Effect::Hardware(HardwareEffect::Load(_)))
    ));
    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 99,
            page_count: 1,
            preview: HardwarePreview::Text {
                lines: vec!["stale".into()],
                limitation: None,
            },
            searchable_text: vec![],
        }),
    );
    assert!(app.hardware.viewer.as_ref().unwrap().loading);
    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 1,
            preview: HardwarePreview::Raster(
                HardwareRaster {
                    width: 2,
                    height: 2,
                    pixels: vec![],
                }
                .into(),
            ),
            searchable_text: vec![],
        }),
    );
    assert!(app.hardware.viewer.as_ref().unwrap().error.is_some());
}

#[test]
fn hardware_search_zoom_page_and_pan_transitions_are_pure() {
    let mut app = App::new(100, 100_000);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![document(
            "board",
            HardwareCategory::Board,
        )])),
    );
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 3,
            preview: HardwarePreview::Text {
                lines: vec!["alpha".into(), "beta alpha".into()],
                limitation: None,
            },
            searchable_text: vec!["alpha".into(), "beta alpha".into()],
        }),
    );
    update(&mut app, Action::Hardware(HardwareAction::BeginSearch));
    for value in "alpha".chars() {
        update(
            &mut app,
            Action::Hardware(HardwareAction::AppendSearch(value)),
        );
    }
    update(
        &mut app,
        Action::Hardware(HardwareAction::NextMatch { backwards: false }),
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::Zoom { delta: 50 }),
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::Pan {
            horizontal: 3,
            vertical: 2,
        }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(
        (
            viewer.match_selection,
            viewer.pan_x,
            viewer.pan_y,
            viewer.zoom_percent
        ),
        (1, 3, 1, 150)
    );
    assert!(matches!(
        update(&mut app, Action::Hardware(HardwareAction::LastPage)),
        Some(Effect::Hardware(HardwareEffect::Load(
            HardwareLoadRequest { page: 3, .. }
        )))
    ));
}

#[test]
fn hardware_pdf_presentation_uses_capability_and_close_preserves_selection() {
    let mut app = App::new(100, 100_000);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![document(
            "board",
            HardwareCategory::Board,
        )])),
    );
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    update(&mut app, Action::Hardware(HardwareAction::CloseViewer));
    assert!(app.hardware.viewer.is_none());
    assert_eq!(app.hardware.selection, 0);

    update(
        &mut app,
        Action::Hardware(HardwareAction::GraphicsCapabilityDetected(
            HardwareGraphicsCapability::Sixel,
        )),
    );
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
}

#[test]
fn hardware_pdf_opens_as_page_and_enables_text_only_after_readable_text_loads() {
    let mut app = App::new(100, 100_000);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![document(
            "board",
            HardwareCategory::Board,
        )])),
    );
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 71,
            preview: HardwarePreview::Raster(
                HardwareRaster {
                    width: 1,
                    height: 1,
                    pixels: vec![HardwareRgb {
                        red: 255,
                        green: 255,
                        blue: 255,
                    }],
                }
                .into(),
            ),
            searchable_text: Vec::new(),
        }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Page);
    assert_eq!(viewer.page_count, 71);
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 71,
            preview: HardwarePreview::Text {
                lines: vec!["Board guide".into()],
                limitation: None,
            },
            searchable_text: vec!["Board guide".into()],
        }),
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Text
    );
}

#[test]
fn hardware_pdf_opens_inline_without_sixel_and_can_find_text() {
    let mut app = App::new(16, 8_192);
    let pdf = document("board", HardwareCategory::Board);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Install(vec![pdf])),
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::GraphicsCapabilityDetected(
            HardwareGraphicsCapability::Unavailable,
        )),
    );

    let open = update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    assert!(matches!(
        open,
        Some(Effect::Hardware(HardwareEffect::Load(
            HardwareLoadRequest { page: 1, .. }
        )))
    ));
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    assert!(app.hardware.viewer.as_ref().unwrap().fit_width);

    update(
        &mut app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation: 1,
            page_count: 2,
            preview: HardwarePreview::Raster(
                HardwareRaster {
                    width: 1,
                    height: 1,
                    pixels: vec![HardwareRgb {
                        red: 255,
                        green: 255,
                        blue: 255,
                    }],
                }
                .into(),
            ),
            searchable_text: vec!["Board guide".into()],
        }),
    );
    update(&mut app, Action::Hardware(HardwareAction::BeginSearch));
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Text
    );
    update(&mut app, Action::Hardware(HardwareAction::FinishSearch));
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    assert!(matches!(
        update(
            &mut app,
            Action::Hardware(HardwareAction::ChangePage { delta: 1 })
        ),
        Some(Effect::Hardware(HardwareEffect::Load(
            HardwareLoadRequest { page: 2, .. }
        )))
    ));
}

#[test]
fn hardware_browser_cannot_add_previous_directory_or_accept_a_cancelled_scan() {
    let mut app = App::new(16, 8192);
    let open = |directory: &str| {
        Action::Hardware(HardwareAction::OpenBrowser {
            directory: directory.into(),
        })
    };
    update(&mut app, open("/tmp/old"));
    let generation = app.hardware.browser.as_ref().unwrap().generation;
    update(&mut app, Action::Hardware(HardwareAction::CancelBrowser));
    update(&mut app, open("/tmp/new"));
    update(
        &mut app,
        Action::Hardware(HardwareAction::BrowserLoaded {
            generation,
            directory: "/tmp/old".into(),
            entries: vec![],
        }),
    );
    let browser = app.hardware.browser.as_mut().unwrap();
    assert!(browser.loading);
    assert_eq!(browser.directory, PathBuf::from("/tmp/new"));
    browser.entries.push(HardwareBrowserEntry {
        path: "/tmp/new/old.pdf".into(),
        name: "old.pdf".into(),
        is_directory: false,
        kind: Some(HardwareDocumentKind::Pdf),
    });
    assert!(update(&mut app, Action::Hardware(HardwareAction::ConfirmAdd)).is_none());
    assert!(app.hardware.documents.is_empty());
}

#[test]
fn hardware_library_selects_added_document_after_category_sort() {
    let mut app = App::new(16, 8192);
    let new = document("alpha", HardwareCategory::Sensors);
    app.hardware.documents = vec![
        document("board", HardwareCategory::Board),
        document("zulu", HardwareCategory::Sensors),
    ];
    app.hardware.browser = Some(HardwareBrowserState {
        directory: "/tmp".into(),
        entries: vec![HardwareBrowserEntry {
            path: new.path.clone(),
            name: new.name(),
            is_directory: false,
            kind: Some(new.kind),
        }],
        category: new.category,
        selection: 0,
        generation: 1,
        loading: false,
        error: None,
    });
    update(&mut app, Action::Hardware(HardwareAction::ConfirmAdd));
    assert_eq!(app.hardware.selected_document(), Some(&new));
}

#[test]
fn hardware_pdf_paging_from_text_to_scan_clears_old_content_and_restores_graphics() {
    let mut app = App::new(16, 8192);
    app.hardware
        .documents
        .push(document("mixed", HardwareCategory::Board));
    app.hardware.graphics_capability = HardwareGraphicsCapability::Sixel;
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    let loaded = |generation, searchable_text| {
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation,
            page_count: 2,
            preview: HardwarePreview::Raster(
                HardwareRaster {
                    width: 1,
                    height: 1,
                    pixels: vec![HardwareRgb {
                        red: 32,
                        green: 44,
                        blue: 55,
                    }],
                }
                .into(),
            ),
            searchable_text,
        })
    };
    update(&mut app, loaded(1, vec!["one".into()]));
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    update(&mut app, Action::Hardware(HardwareAction::LastPage));
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert!(viewer.loading && viewer.searchable_text.is_empty() && viewer.preview.is_none());
    update(&mut app, loaded(2, vec![]));
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
}

#[test]
fn hardware_pdf_text_navigation_stays_in_bounds_and_resumes_on_next_match() {
    use crate::update_with_workspace_authority;
    let mut app = App::new(16, 8192);
    app.hardware
        .documents
        .push(document("test", HardwareCategory::Board));
    let mut send = |action| update_with_workspace_authority(&mut app, Action::Hardware(action));
    assert!(matches!(
        send(HardwareAction::OpenSelected),
        Some(Effect::Hardware(HardwareEffect::Load(_)))
    ));
    send(HardwareAction::PreviewLoaded {
        generation: 1,
        page_count: 1,
        preview: HardwarePreview::Raster(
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
        ),
        searchable_text: vec!["one".into(), "two".into(), "three".into()],
    });
    send(HardwareAction::BeginSearch);
    send(HardwareAction::AppendSearch('o'));
    send(HardwareAction::FinishSearch);
    send(HardwareAction::Pan {
        horizontal: isize::MAX,
        vertical: isize::MAX,
    });
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!((viewer.pan_x, viewer.pan_y), (4, 2));
    update_with_workspace_authority(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    update_with_workspace_authority(
        &mut app,
        Action::Hardware(HardwareAction::NextMatch { backwards: false }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Text);
    assert_eq!((viewer.pan_x, viewer.pan_y), (0, 1));
}
