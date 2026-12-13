use super::*;
use yoctui_model::{
    HardwareBrowserEntry, HardwareBrowserState, HardwareCategory, HardwareDocument,
    HardwareDocumentKind, HardwarePresentation, HardwarePreview, HardwareViewerState,
};

fn document() -> HardwareDocument {
    HardwareDocument {
        path: PathBuf::from("/tmp/romulus-board.pdf"),
        category: HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    }
}

#[test]
fn hardware_library_and_browser_render_responsively() {
    let mut app = App::new(100, 100_000);
    app.screen = Screen::Hardware;
    app.focus = FocusTarget::Workspace;
    app.hardware.documents.push(document());
    let wide = rendered_text(&app, 160, 42);
    assert!(wide.contains("Hardware · document library"));
    assert!(wide.contains("romulus-board.pdf"));

    app.hardware.browser = Some(HardwareBrowserState {
        directory: PathBuf::from("/tmp"),
        entries: vec![HardwareBrowserEntry {
            path: PathBuf::from("/tmp/board.kicad_sch"),
            name: "board.kicad_sch".into(),
            is_directory: false,
            kind: Some(HardwareDocumentKind::Kicad),
        }],
        selection: 0,
        category: HardwareCategory::Soc,
        generation: 1,
        loading: false,
        error: None,
    });
    let narrow = rendered_text(&app, 80, 24);
    assert!(narrow.contains("Directory: /tmp"), "{narrow}");
    assert!(narrow.contains("board.kicad_sch"), "{narrow}");
    assert!(narrow.contains("Add to: SoC"), "{narrow}");
}

#[test]
fn hardware_viewer_keeps_navigator_and_shows_search_tools() {
    let mut app = App::new(100, 100_000);
    app.screen = Screen::Hardware;
    app.focus = FocusTarget::Workspace;
    app.hardware.viewer = Some(HardwareViewerState {
        document: document(),
        generation: 1,
        page: 2,
        page_count: 4,
        zoom_percent: 125,
        fit_width: false,
        presentation: HardwarePresentation::Text,
        pdf: Default::default(),
        pan_x: 0,
        pan_y: 0,
        loading: false,
        preview: Some(HardwarePreview::Text {
            lines: vec!["Romulus board schematic".into(), "power rail".into()],
            limitation: None,
        }),
        searchable_text: vec!["Romulus board schematic".into(), "power rail".into()],
        query: "power".into(),
        searching: false,
        matches: vec![1],
        match_selection: 0,
        error: None,
    });
    let output = rendered_text(&app, 120, 32);
    assert!(output.contains("page 2/4 · zoom 125%"));
    assert!(output.contains("Romulus board schematic"));
    assert!(output.contains("Search: power · 1/1"));
    assert!(output.contains("Navigator"));
    assert!(!output.contains("Inspector"));
    assert!(output.contains("Tab Navigator"));
}

#[test]
fn hardware_image_raster_keeps_complete_page_half_block_fit() {
    let mut app = App::new(100, 100_000);
    app.hardware.viewer = Some(HardwareViewerState {
        document: HardwareDocument {
            path: PathBuf::from("/tmp/board.png"),
            category: HardwareCategory::Board,
            kind: HardwareDocumentKind::Raster,
        },
        generation: 1,
        page: 1,
        page_count: 1,
        zoom_percent: 100,
        fit_width: false,
        presentation: HardwarePresentation::Page,
        pdf: Default::default(),
        pan_x: 0,
        pan_y: 0,
        loading: false,
        preview: None,
        searchable_text: Vec::new(),
        query: String::new(),
        searching: false,
        matches: Vec::new(),
        match_selection: 0,
        error: None,
    });
    let raster = yoctui_model::HardwareRaster {
        width: 900,
        height: 1200,
        pixels: Vec::new(),
    };
    let fit = crate::hardware_raster_render::raster_geometry(
        Rect::new(0, 0, 200, 48),
        app.hardware.viewer.as_ref().unwrap(),
        &raster,
        false,
    );
    assert_eq!((fit.target_width, fit.target_height), (72, 96));
    assert_eq!((fit.offset_x, fit.offset_y), (64, 0));
}

#[test]
fn hardware_pdf_draws_raster_and_text_without_sixel() {
    let mut app = App::new(100, 100_000);
    app.screen = Screen::Hardware;
    app.focus = FocusTarget::Workspace;
    app.hardware.graphics_capability = yoctui_model::HardwareGraphicsCapability::Unavailable;
    app.hardware.viewer = Some(HardwareViewerState {
        document: document(),
        generation: 7,
        page: 1,
        page_count: 71,
        zoom_percent: 100,
        fit_width: false,
        presentation: HardwarePresentation::Text,
        pdf: Default::default(),
        pan_x: 0,
        pan_y: 0,
        loading: false,
        preview: Some(HardwarePreview::Raster(
            yoctui_model::HardwareRaster {
                width: 1,
                height: 1,
                pixels: vec![yoctui_model::HardwareRgb {
                    red: 255,
                    green: 255,
                    blue: 255,
                }],
            }
            .into(),
        )),
        searchable_text: vec!["SMARC carrier user guide".into()],
        query: String::new(),
        searching: false,
        matches: Vec::new(),
        match_selection: 0,
        error: None,
    });
    let fallback = rendered_text(&app, 120, 32);
    assert!(fallback.contains("Text"), "{fallback}");
    assert!(fallback.contains("SMARC carrier user guide"), "{fallback}");
    assert!(
        !fallback.contains("Native terminal graphics unavailable"),
        "{fallback}"
    );
    assert!(fallback.contains("Esc library"), "{fallback}");

    app.hardware.viewer.as_mut().unwrap().presentation = HardwarePresentation::Page;
    app.hardware
        .viewer
        .as_mut()
        .unwrap()
        .searchable_text
        .clear();
    for (width, height) in [(160, 45), (100, 30), (80, 24)] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| render(frame, &app)).unwrap();
        assert!(rendered_text(&app, width, height).contains("Terminal page"));
        assert!(
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .any(|cell| { cell.bg == Color::Rgb(255, 255, 255) }),
            "PDF page did not paint cells at {width}x{height}"
        );
    }
    assert!(crate::hardware_native_raster_projection(&app, 160, 45).is_none());

    app.hardware.graphics_capability = yoctui_model::HardwareGraphicsCapability::Sixel;
    app.hardware.viewer.as_mut().unwrap().presentation = HardwarePresentation::Page;
    let projection = crate::hardware_native_raster_projection(&app, 120, 32).unwrap();
    assert_eq!(projection.area.x, 22);
    assert!(projection.area.width > 0 && projection.area.height > 0);
    app.operation_display.list_open = true;
    assert!(crate::hardware_native_raster_projection(&app, 120, 32).is_none());
    app.operation_display.list_open = false;
    app.hardware.viewer.as_mut().unwrap().error = Some("Conversion failed".into());
    assert!(crate::hardware_native_raster_projection(&app, 120, 32).is_none());
}

#[test]
fn hardware_pdf_reader_displays_searchable_glyphs_and_labels_recognized_text() {
    use yoctui_model::{
        Action, HardwareAction, HardwareGraphicsCapability, HardwareRaster, HardwareRgb, update,
    };
    let mut app = App::new(100, 100_000);
    app.screen = Screen::Hardware;
    app.hardware.graphics_capability = HardwareGraphicsCapability::Octants;
    app.hardware.documents.push(HardwareDocument {
        path: PathBuf::from(
            "/tmp/very-long-document-name-for-the-carrier-board-reference-user-guide.pdf",
        ),
        ..document()
    });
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
            searchable_text: vec![],
        }),
    );
    assert!(rendered_text(&app, 100, 30).contains("Reading text locally"));
    update(
        &mut app,
        Action::Hardware(HardwareAction::PdfOcrFinished {
            generation: 1,
            result: Ok(vec![
                "Customer Service".into(),
                String::new(),
                "Check the board revision before you choose the appropriate diagram.".into(),
                "The following pages list which connectors are available on each board.".into(),
            ]),
        }),
    );
    for (width, height) in [(80, 24), (100, 30), (155, 44)] {
        let rendered = rendered_text(&app, width, height);
        assert!(rendered.contains("Terminal page"), "{rendered}");
        assert!(!rendered.contains("Customer Service"));
        assert!(rendered.contains("[v Read text]"));
    }
    update(
        &mut app,
        Action::Hardware(HardwareAction::TogglePresentation),
    );
    for (width, height) in [(80, 24), (100, 30), (155, 44)] {
        let rendered = rendered_text(&app, width, height);
        assert!(rendered.contains("page 1/71 · Text · OCR"), "{rendered}");
        assert!(rendered.contains("Customer Service"));
        assert!(rendered.contains("Check the board revision"));
        assert!(rendered.contains("[v Original PDF]"));
    }
}
