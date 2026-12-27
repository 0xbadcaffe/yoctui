use super::*;

#[tokio::test]
async fn hardware_project_background_worker_installs_typed_browse_results() {
    let root = std::env::temp_dir().join(format!(
        "yoctui-project-worker-{}-{}",
        std::process::id(),
        NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("artifact.bin"), [0, 1, 2, 255]).unwrap();
    let mut app = App::new(32, 4096);
    let mut io = HardwareIo::default();
    let effect = yoctui_model::update(
        &mut app,
        Action::Hardware(HardwareAction::Project(
            yoctui_model::HardwareProjectAction::Request(
                yoctui_model::HardwareProjectOperation::ImportBrowse {
                    directory: root.clone(),
                },
            ),
        )),
    )
    .unwrap();
    io.submit(effect);
    tokio::time::timeout(Duration::from_secs(5), async {
        while !io.poll(&mut app).await {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(!app.hardware.projects.loading);
    assert_eq!(
        app.hardware.projects.import_browser.as_ref().unwrap().1[0].kind,
        None
    );
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn hardware_project_txt_is_searchable_and_binary_schematic_has_an_honest_limitation() {
    let root = std::env::temp_dir().join(format!(
        "yoctui-hardware-preview-{}-{}",
        std::process::id(),
        NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&root).unwrap();
    let txt = root.join("notes.txt");
    fs::write(&txt, "Bootloader complete\nKernel testing\n").unwrap();
    let request = HardwareLoadRequest {
        generation: 1,
        document: yoctui_model::HardwareDocument {
            path: txt,
            category: yoctui_model::HardwareCategory::Other,
            kind: HardwareDocumentKind::Text,
        },
        page: 1,
    };
    let HardwareAction::PreviewLoaded {
        preview,
        searchable_text: searchable,
        ..
    } = load_document(request).await.unwrap()
    else {
        panic!("expected preview")
    };
    assert_eq!(searchable, vec!["Bootloader complete", "Kernel testing"]);
    assert!(matches!(
        preview,
        HardwarePreview::Source(ref content) if content == "Bootloader complete\nKernel testing\n"
    ));
    let schematic = root.join("board.SchDoc");
    fs::write(&schematic, [0xd0, 0xcf, 0x11, 0xe0]).unwrap();
    let request = HardwareLoadRequest {
        generation: 2,
        document: yoctui_model::HardwareDocument {
            path: schematic,
            category: yoctui_model::HardwareCategory::Other,
            kind: HardwareDocumentKind::Altium,
        },
        page: 1,
    };
    let HardwareAction::PreviewLoaded {
        preview,
        searchable_text: searchable,
        ..
    } = load_document(request.clone()).await.unwrap()
    else {
        panic!("expected preview")
    };
    assert!(searchable.is_empty());
    assert!(
        matches!(preview, HardwarePreview::Text { limitation: Some(message), .. } if message.contains("board.pdf") && message.contains("native Altium/Xpedition rendering is unavailable"))
    );
    let path = root.join("board.PDF");
    fs::write(&path, b"%PDF-1.7").unwrap();
    assert_eq!(
        load_document(request).await.unwrap(),
        HardwareAction::SchematicExport {
            generation: 2,
            path
        }
    );
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn hardware_desktop_failure_does_not_strand_the_latest_queued_preview() {
    let mut app = App::new(32, 4096);
    let mut io = HardwareIo::default();
    let path = temporary_path("missing").with_extension("pdf");
    app.hardware.documents.push(yoctui_model::HardwareDocument {
        path: path.clone(),
        category: yoctui_model::HardwareCategory::Board,
        kind: HardwareDocumentKind::Pdf,
    });
    app.hardware.documents.push(yoctui_model::HardwareDocument {
        path: path.with_extension("png"),
        category: yoctui_model::HardwareCategory::Board,
        kind: HardwareDocumentKind::Raster,
    });
    yoctui_model::update(&mut app, Action::Hardware(HardwareAction::OpenSelected));
    io.submit(
        yoctui_model::update(&mut app, Action::Hardware(HardwareAction::OpenDesktop)).unwrap(),
    );
    yoctui_model::update(&mut app, Action::Hardware(HardwareAction::CloseViewer));
    assert!(app.hardware.viewer.is_none());
    app.hardware.selection = 1;
    for action in [HardwareAction::OpenSelected, HardwareAction::Reload] {
        io.submit(yoctui_model::update(&mut app, Action::Hardware(action)).unwrap());
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        for _ in 0..2 {
            while !io.poll(&mut app).await {
                tokio::task::yield_now().await;
            }
        }
    })
    .await
    .unwrap();
    let viewer = app.hardware.viewer.as_ref().unwrap();
    assert_eq!(viewer.document.kind, HardwareDocumentKind::Raster);
    assert!(!viewer.loading);
    assert!(viewer.error.as_deref().unwrap().contains("missing"));
    assert!(
        app.notification
            .as_deref()
            .unwrap()
            .contains("Opening PDF failed")
    );
}

#[tokio::test]
async fn hardware_pdf_rejects_invalid_header_before_conversion() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("board.pdf");
    fs::write(&path, b"invalid").unwrap();
    let error = load_document(HardwareLoadRequest {
        generation: 1,
        document: yoctui_model::HardwareDocument {
            path,
            category: yoctui_model::HardwareCategory::Board,
            kind: HardwareDocumentKind::Pdf,
        },
        page: 1,
    })
    .await
    .unwrap_err();
    assert!(error.to_string().contains("no PDF header"));
}

#[tokio::test]
async fn hardware_pdf_converts_only_the_requested_page_and_its_text() {
    if !["pdftoppm", "pdftotext", "pdfinfo"]
        .into_iter()
        .all(program_exists)
    {
        return;
    }
    // Two pages of different shapes. A first-page-only renderer would be square.
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("board guide.PDF");
    let stream = "BT /F1 12 Tf 10 40 Td (Connector) Tj ET";
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for object in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Resources << /Font << /F1 5 0 R >> >> /Contents 6 0 R >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        &format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ),
    ] {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", offsets.len()));
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 7\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 7 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    ));
    fs::write(&path, pdf).unwrap();
    let action = load_document(HardwareLoadRequest {
        generation: 9,
        document: yoctui_model::HardwareDocument {
            path,
            category: yoctui_model::HardwareCategory::Board,
            kind: HardwareDocumentKind::Pdf,
        },
        page: 2,
    })
    .await
    .unwrap();
    let HardwareAction::PreviewLoaded {
        generation: 9,
        page_count: 2,
        preview: HardwarePreview::Raster(raster),
        searchable_text,
    } = action
    else {
        panic!("expected a two-page PDF preview")
    };
    assert_eq!(raster.width, raster.height * 2);
    if std::process::Command::new("pdftotext")
        .arg("-h")
        .output()
        .is_ok_and(|help| String::from_utf8_lossy(&help.stderr).contains("-tsv"))
    {
        let label = raster
            .pdf_lines
            .iter()
            .find(|line| line.text == "Connector")
            .unwrap();
        assert!(label.x.start.abs_diff(raster.width / 20) <= 1);
        assert!(label.ink.green < label.paper.green);
    }
    assert!(
        searchable_text
            .iter()
            .any(|line| line.contains("Connector"))
    );
}

#[test]
fn hardware_pdf_layout_ignores_missing_invalid_and_invisible_text() {
    let white = HardwareRgb {
        red: 255,
        green: 255,
        blue: 255,
    };
    let mut raster = HardwareRaster {
        width: 80,
        height: 40,
        pixels: vec![white; 3200],
        pdf_lines: Vec::new(),
    };
    let page = "1\t1\t0\t0\t0\t0\t0\t0\t80\t40\t-1\t###PAGE###\n";
    let label =
        "4\t1\t0\t0\t0\t0\t0\t0\t80\t40\t-1\t###LINE###\n5\t1\t0\t0\t0\t0\t0\t0\t12\t6\t100\tABC";
    let data = format!("{page}{label}");
    assert!(pdf_layout::lines(&raster, &data).is_empty());
    for pixel in &mut raster.pixels[0..500] {
        *pixel = HardwareRgb {
            red: 0,
            green: 60,
            blue: 128,
        };
    }
    assert!(pdf_layout::lines(&raster, label).is_empty());
    assert!(pdf_layout::lines(&raster, &data.replace("80", "NaN")).is_empty());
    let lines = pdf_layout::lines(&raster, &data);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "ABC");
    assert_eq!(lines[0].paper, white);
}
