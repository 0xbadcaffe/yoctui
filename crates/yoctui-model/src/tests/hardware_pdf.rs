use super::*;

fn open(graphics: HardwareGraphicsCapability) -> App {
    let mut app = App::new(16, 8_192);
    app.hardware.graphics_capability = graphics;
    app.hardware.documents.push(HardwareDocument {
        path: "/tmp/board.pdf".into(),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    });
    update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    app
}

fn preview(app: &mut App, text: Vec<String>) -> Option<Effect> {
    let generation = app.hardware.viewer.as_ref().unwrap().generation;
    update(
        app,
        Action::Hardware(HardwareAction::PreviewLoaded {
            generation,
            page_count: 71,
            preview: HardwarePreview::Raster(
                HardwareRaster {
                    width: 1,
                    height: 1,
                    pixels: vec![HardwareRgb {
                        red: 1,
                        green: 2,
                        blue: 3,
                    }],
                }
                .into(),
            ),
            searchable_text: text,
        }),
    )
}

fn prose() -> Vec<String> {
    vec![
        "Customer Service".into(),
        "".into(),
        "This board uses two separate channels for its display and storage devices.".into(),
        "Use the supplied cables when connecting both peripherals to this connector.".into(),
    ]
}

fn recognized(generation: u64) -> Action {
    Action::Hardware(HardwareAction::PdfOcrFinished {
        generation,
        result: Ok(prose()),
    })
}

#[test]
fn hardware_pdf_prose_keeps_its_original_layout_until_text_is_requested() {
    for graphics in [
        HardwareGraphicsCapability::Octants,
        HardwareGraphicsCapability::Unavailable,
        HardwareGraphicsCapability::Sixel,
    ] {
        let mut app = open(graphics);
        assert!(preview(&mut app, prose()).is_none());
        let viewer = app.hardware.viewer.as_ref().unwrap();
        assert_eq!(viewer.presentation, HardwarePresentation::Page);
        assert!(matches!(viewer.preview, Some(HardwarePreview::Raster(_))));
        assert_eq!(viewer.searchable_text, prose());
        update(
            &mut app,
            Action::Hardware(HardwareAction::TogglePresentation),
        );
        assert_eq!(
            app.hardware.viewer.as_ref().unwrap().presentation,
            HardwarePresentation::Text
        );
        update(&mut app, Action::Hardware(HardwareAction::CloseViewer));
        update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
        preview(&mut app, prose());
        assert_eq!(
            app.hardware.viewer.as_ref().unwrap().presentation,
            HardwarePresentation::Page
        );
        update(&mut app, Action::Hardware(HardwareAction::LastPage));
        preview(&mut app, Vec::new());
        update(&mut app, recognized(3));
        let viewer = app.hardware.viewer.as_ref().unwrap();
        assert_eq!(viewer.pdf.ocr, HardwareOcr::Recognized);
        assert_eq!(viewer.presentation, HardwarePresentation::Page);
        assert_eq!(viewer.searchable_text, prose());
    }
}

#[test]
fn hardware_pdf_toggle_during_ocr_can_be_requested_and_cancelled() {
    for count in [1, 2] {
        let mut app = open(HardwareGraphicsCapability::Octants);
        preview(&mut app, Vec::new());
        for _ in 0..count {
            update(
                &mut app,
                Action::Hardware(HardwareAction::TogglePresentation),
            );
        }
        update(&mut app, recognized(1));
        let view = app.hardware.viewer.as_ref().unwrap().presentation;
        assert_eq!(
            view,
            if count == 1 {
                HardwarePresentation::Text
            } else {
                HardwarePresentation::Page
            }
        );
    }
}

#[test]
fn hardware_pdf_explicit_text_survives_short_pages_but_never_blanks_a_scan() {
    let mut app = open(HardwareGraphicsCapability::Unavailable);
    preview(&mut app, vec!["A short caption".into()]);
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::ChangePage { delta: 1 }),
    );
    preview(&mut app, vec!["Second short caption".into()]);
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Text);
    assert_eq!(viewer.searchable_text, ["Second short caption"]);
    update(
        &mut app,
        Action::Hardware(HardwareAction::ChangePage { delta: 1 }),
    );
    preview(&mut app, Vec::new());
    assert_eq!(
        app.hardware.viewer.as_ref().unwrap().presentation,
        HardwarePresentation::Page
    );
    update(
        &mut app,
        Action::Hardware(HardwareAction::PdfOcrFinished {
            generation: 3,
            result: Ok(vec!["Third scanned caption".into()]),
        }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Text);
    assert_eq!(viewer.searchable_text, ["Third scanned caption"]);
}

#[test]
fn hardware_pdf_ocr_search_recovers_image_only_text_and_ignores_late_results() {
    let mut app = open(HardwareGraphicsCapability::Octants);
    assert!(matches!(
        preview(&mut app, vec!["6".into()]),
        Some(Effect::Hardware(HardwareEffect::RecognizePdf {
            request: HardwareLoadRequest {
                generation: 1,
                page: 1,
                ..
            },
            ..
        }))
    ));
    update(&mut app, Action::Hardware(HardwareAction::LastPage));
    preview(&mut app, vec![]);
    update(&mut app, recognized(1));
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert!(viewer.searchable_text.is_empty());
    assert_eq!(viewer.pdf.ocr, HardwareOcr::Reading);
    update(&mut app, Action::Hardware(HardwareAction::BeginSearch));
    for c in "storage".chars() {
        update(&mut app, Action::Hardware(HardwareAction::AppendSearch(c)));
    }
    update(&mut app, Action::Hardware(HardwareAction::FinishSearch));
    update(&mut app, recognized(2));
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.pdf.ocr, HardwareOcr::Recognized);
    assert_eq!(viewer.presentation, HardwarePresentation::Text);
    assert_eq!(viewer.searchable_text, prose());
    assert_eq!(viewer.matches, [2]);
    assert_eq!(viewer.pan_y, 2);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Zoom { delta: 25 }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Page);
    assert_eq!((viewer.zoom_percent, viewer.pan_y), (125, 0));
}

#[test]
fn hardware_pdf_late_ocr_respects_pan_and_failure_keeps_the_page_usable() {
    let mut app = open(HardwareGraphicsCapability::Octants);
    preview(&mut app, vec![]);
    update(
        &mut app,
        Action::Hardware(HardwareAction::Pan {
            horizontal: 0,
            vertical: 6,
        }),
    );
    update(&mut app, recognized(1));
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.presentation, HardwarePresentation::Page);
    assert_eq!(viewer.pan_y, 6);
    assert_eq!(viewer.searchable_text, prose());
    update(&mut app, Action::Hardware(HardwareAction::LastPage));
    preview(&mut app, vec!["J20".into()]);
    update(
        &mut app,
        Action::Hardware(HardwareAction::PdfOcrFinished {
            generation: 2,
            result: Err(HardwareOcr::Missing),
        }),
    );
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.pdf.ocr, HardwareOcr::Missing);
    assert_eq!(viewer.searchable_text, ["J20"]);
    assert!(!viewer.loading && viewer.error.is_none());
    assert!(matches!(viewer.preview, Some(HardwarePreview::Raster(_))));
}
