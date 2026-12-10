use super::*;

fn fixture_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("yoctui-hardware-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn hardware_browser_returns_only_supported_regular_non_symlink_entries() {
    let root = fixture_root("browse");
    fs::create_dir(root.join("subdir")).unwrap();
    fs::write(root.join("board.kicad_sch"), "(kicad_sch)").unwrap();
    fs::write(root.join("notes.txt"), "ignored").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("board.kicad_sch"), root.join("link.pdf")).unwrap();

    let (_, entries) = browse_directory(&root).unwrap();
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        vec!["subdir", "board.kicad_sch", "notes.txt"]
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn pdf_text_rejects_private_use_glyphs_and_keeps_readable_content() {
    assert!(readable_pdf_lines("\u{f084}\u{f020}\n\u{c}").is_empty());
    assert!(readable_pdf_lines("──── ◇ ────").is_empty());
    assert_eq!(
        readable_pdf_lines("Board \u{f084} user guide\nPage 1"),
        vec!["Board  user guide", "Page 1"]
    );
}

#[tokio::test]
async fn hardware_loader_decodes_bounded_raster_and_rejects_symlink() {
    let root = fixture_root("raster");
    let path = root.join("sensor.png");
    image::RgbImage::from_pixel(4, 3, image::Rgb([1, 2, 3]))
        .save(&path)
        .unwrap();
    let request = HardwareLoadRequest {
        generation: 7,
        document: yoctui_model::HardwareDocument {
            path: path.clone(),
            category: yoctui_model::HardwareCategory::Sensors,
            kind: HardwareDocumentKind::Raster,
        },
        page: 1,
        pdf_load: HardwarePdfLoad::Page,
    };
    let (_, preview, _) = load_document(request.clone()).await.unwrap();
    assert!(matches!(
        preview,
        HardwarePreview::Raster(HardwareRaster {
            width: 4,
            height: 3,
            ..
        })
    ));

    #[cfg(unix)]
    {
        let link = root.join("link.png");
        std::os::unix::fs::symlink(path, &link).unwrap();
        let mut linked = request;
        linked.document.path = link;
        assert!(
            load_document(linked)
                .await
                .unwrap_err()
                .to_string()
                .contains("non-symlink")
        );
    }
    let _ = fs::remove_dir_all(root);
}

#[tokio::test]
async fn hardware_loader_retains_detail_up_to_the_bounded_raster_edge() {
    let root = fixture_root("detail");
    let path = root.join("board.png");
    image::RgbImage::from_pixel(1600, 900, image::Rgb([12, 34, 56]))
        .save(&path)
        .unwrap();
    let request = HardwareLoadRequest {
        generation: 8,
        document: yoctui_model::HardwareDocument {
            path,
            category: yoctui_model::HardwareCategory::Board,
            kind: HardwareDocumentKind::Raster,
        },
        page: 1,
        pdf_load: HardwarePdfLoad::Page,
    };
    let (_, preview, _) = load_document(request).await.unwrap();
    assert!(matches!(
        preview,
        HardwarePreview::Raster(HardwareRaster {
            width: 1200,
            height: 675,
            ..
        })
    ));
    let _ = fs::remove_dir_all(root);
}
