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
    io.submit(
        yoctui_model::update(&mut app, Action::Hardware(HardwareAction::OpenSelected)).unwrap(),
    );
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
async fn hardware_pdf_cannot_use_the_preview_loader() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("board.pdf");
    fs::write(&path, b"%PDF-1.4").unwrap();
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
    assert!(error.to_string().contains("desktop reader"));
}
