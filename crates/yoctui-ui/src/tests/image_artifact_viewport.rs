use super::*;

fn artifacts_app(total: usize) -> App {
    let mut app = App::new(20, 20_000);
    app.screen = Screen::Images;
    app.focus = FocusTarget::Workspace;
    let artifacts = (0..total)
        .map(|index| yoctui_model::ImageArtifact {
            identity: yoctui_model::ImageArtifactIdentity {
                machine: "qemux86-64".into(),
                image: format!("core-image-with-a-really-long-recipe-name-{index:03}"),
                path: format!(
                    "/deploy/qemux86-64/file-{index:03}-with-a-very-long-deploy-name.dts"
                )
                .into(),
            },
            kind: yoctui_model::ImageArtifactKind::Other,
            size_bytes: ImageArtifactField::Available(8192),
            modified_unix_seconds: ImageArtifactField::Available(1_700_000_000),
            checksums: ImageArtifactField::Unavailable,
            manifests: ImageArtifactField::Unavailable,
            licenses: ImageArtifactField::Unavailable,
            spdx: ImageArtifactField::Unavailable,
            wic_files: ImageArtifactField::Unavailable,
        })
        .collect::<Vec<_>>();
    app.image_artifact_selection = artifacts.first().map(|artifact| artifact.identity.clone());
    app.image_artifacts = ImageArtifactInventoryState::Partial {
        request: yoctui_model::ImageArtifactRequest {
            generation: 1,
            machine: "qemux86-64".into(),
        },
        inventory: yoctui_model::ImageArtifactInventory {
            machine: "qemux86-64".into(),
            deploy_directory: ImageArtifactField::Available("/deploy/qemux86-64".into()),
            artifacts,
        },
        limitations: vec!["skipped symlink".into()],
    };
    app
}

#[test]
fn image_artifact_viewport_keeps_every_selection_visible_with_long_wrapping_names() {
    let mut app = artifacts_app(80);
    // Draw the actual pane without the Inspector: it must not mask a hidden row.
    for (width, height) in [(140, 35), (85, 18), (60, 12), (40, 10)] {
        update(&mut app, Action::SelectImageArtifact { delta: isize::MIN });
        for index in 0..80 {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| image_artifacts_workspace(frame, &app, frame.area()))
                .unwrap();
            let text = buffer_text(terminal.backend().buffer());
            assert!(
                text.contains(&format!("file-{index:03}")),
                "{width}x{height} index {index}: {text}"
            );
            update(&mut app, Action::SelectImageArtifact { delta: 1 });
        }
        for delta in [-1, -10, isize::MIN, 10, isize::MAX] {
            update(&mut app, Action::SelectImageArtifact { delta });
            let file = app
                .selected_image_artifact()
                .unwrap()
                .identity
                .path
                .file_name()
                .unwrap()
                .to_string_lossy();
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| image_artifacts_workspace(frame, &app, frame.area()))
                .unwrap();
            let text = buffer_text(terminal.backend().buffer());
            assert!(text.contains(&file[..8]), "{text}");
        }
    }
}

#[test]
fn image_artifact_metadata_is_readable_and_tiny_empty_views_do_not_panic() {
    let expected = super::super::image_inspector::image_artifact_timestamp(Some(1_700_000_000));
    assert_ne!(expected, "unavailable");
    assert_eq!(
        super::super::image_inspector::image_artifact_timestamp(None),
        "unavailable"
    );
    assert_eq!(
        super::super::image_inspector::image_artifact_timestamp(Some(u64::MAX)),
        "unavailable"
    );
    let app = artifacts_app(1);
    let mut terminal = Terminal::new(TestBackend::new(140, 20)).unwrap();
    terminal
        .draw(|frame| image_artifacts_workspace(frame, &app, frame.area()))
        .unwrap();
    let text = buffer_text(terminal.backend().buffer());
    assert!(
        text.contains("8192") && text.contains(&expected) && text.contains("Modified (local)"),
        "{text}"
    );
    let inspector = super::super::image_inspector::image_artifact_inspector_text(&app);
    assert!(
        inspector.contains("8192 bytes")
            && inspector.contains(&format!("Last modified (local): {expected}"))
    );
    for total in [0, 1, 80] {
        let app = artifacts_app(total);
        for (width, height) in [(1, 1), (20, 3), (45, 8)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| image_artifacts_workspace(frame, &app, frame.area()))
                .unwrap();
        }
    }
}

#[test]
fn image_artifact_timestamp_respects_local_timezone() {
    // Isolate timezone changes in child processes; never mutate TZ in parallel tests.
    if let Ok(expected) = std::env::var("YOCTUI_TIMESTAMP_EXPECTED") {
        let seconds = std::env::var("YOCTUI_TIMESTAMP_SECONDS")
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(
            super::super::image_inspector::image_artifact_timestamp(Some(seconds)),
            expected
        );
        return;
    }
    for (zone, seconds, expected) in [
        ("UTC", 1_700_000_000_u64, "2023-11-14 22:13:20 +0000"),
        ("Asia/Jerusalem", 1_700_000_000, "2023-11-15 00:13:20 +0200"),
        ("Asia/Jerusalem", 1_781_481_600, "2026-06-15 03:00:00 +0300"),
        ("America/New_York", 0, "1969-12-31 19:00:00 -0500"),
    ] {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::image_artifact_viewport::image_artifact_timestamp_respects_local_timezone",
                "--nocapture",
            ])
            .env("TZ", zone)
            .env("YOCTUI_TIMESTAMP_EXPECTED", expected)
            .env("YOCTUI_TIMESTAMP_SECONDS", seconds.to_string())
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{zone}: {}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

fn buffer_text(buffer: &ratatui::buffer::Buffer) -> String {
    buffer.content().iter().map(|cell| cell.symbol()).collect()
}

#[test]
fn compact_images_tabs_match_mouse_targets_across_resizes() {
    use yoctui_app::{MouseInput, MouseKind, mouse_action_for_app};
    let mut app = artifacts_app(5);
    app.preferences.mouse_enabled = true;
    app.inspector_visible = true;
    for (width, height) in [
        (80, 24),
        (99, 24),
        (100, 30),
        (101, 31),
        (112, 28),
        (130, 24),
        (136, 30),
        (160, 50),
    ] {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        for (index, selected) in ImagesView::ALL.iter().enumerate() {
            app.images_view = *selected;
            terminal
                .draw(|frame| render_at(frame, &app, literal_now()))
                .unwrap();
            let buffer = terminal.backend().buffer();
            let (row, tabs) = (0..height)
                .find_map(|row| {
                    let line: String = (0..width).map(|x| buffer[(x, row)].symbol()).collect();
                    line.contains("1 Artifacts").then_some((row, line))
                })
                .unwrap_or_else(|| panic!("No tabs at {width}x{height}: {}", buffer_text(buffer)));
            for (target, label) in ["Artifacts", "Packages", "Files", "systemd", "D-Bus", "udev"]
                .iter()
                .enumerate()
            {
                let offset = tabs
                    .to_lowercase()
                    .find(&label.to_lowercase())
                    .unwrap_or_else(|| panic!("missing {label} at {width}x{height}: {tabs}"));
                if target == index {
                    continue;
                }
                let first = tabs[..offset].chars().count() as u16;
                for column in [first, first + label.len() as u16 - 1] {
                    let mouse = MouseInput {
                        kind: MouseKind::Down,
                        column,
                        row,
                    };
                    assert_eq!(
                        mouse_action_for_app(mouse, &app, width, height),
                        Some(Action::ShiftImagesView {
                            delta: target as isize - index as isize
                        }),
                        "{width}x{height} from {selected:?} to {label} at {column}: {tabs}"
                    );
                }
            }
        }
    }
}

#[test]
fn narrow_artifacts_preserve_filename_extensions_and_metadata() {
    let app = artifacts_app(5);
    let output = rendered_text(&app, 80, 24);
    for value in ["file-000", "…", ".dts", "8192", "Modified (local)"] {
        assert!(output.contains(value), "{value}: {output}");
    }
    let file = "固件-\n设备-very-long-name-e\u{301}.dtb";
    let name = image_render::artifact_filename(file.to_owned(), 16);
    assert!(
        name.starts_with("固件-") && name.ends_with("e\u{301}.dtb"),
        "{name}"
    );
    assert!(Line::from(name).width() <= 16);
}

#[test]
fn artifact_context_fits_both_names_and_changes_hints_with_input_mode() {
    let mut app = artifacts_app(1);
    app.build_environment =
        BuildEnvironmentState::Connected(yoctui_model::BuildEnvironmentProfile {
            source_dir: "/source".into(),
            build_dir: "/build".into(),
            init_script: "/source/oe-init-build-env".into(),
        });
    app.available_images = vec![
        "petalinux-image-minimal".into(),
        "core-image-minimal".into(),
    ];
    app.workspace
        .variables
        .insert("MACHINE".into(), "refdes-xu5-pe1-xczu2cg".into());
    app.build.target = Some("petalinux-image-minimal".into());
    let render = |app: &App, width| {
        let mut terminal = Terminal::new(TestBackend::new(width, 18)).unwrap();
        terminal
            .draw(|frame| image_artifacts_workspace(frame, app, frame.area()))
            .unwrap();
        buffer_text(terminal.backend().buffer())
    };
    let text = render(&app, 60);
    assert!(
        text.contains("refdes-xu5-pe1-xczu2cg · petalinux-image-minimal"),
        "{text}"
    );
    assert!(
        text.contains("i Select image (2)  b Review build  Enter Open"),
        "{text}"
    );
    assert!(!text.contains("Alt+r"));
    app.build.target = Some("multi-配置-very-long-image-name-for-a-board".repeat(2));
    let compact = render(&app, 44);
    assert!(
        compact.contains("… · multi-配")
            && compact.contains("置")
            && compact.contains("b Review build"),
        "{compact}"
    );
    app.image_artifact_searching = true;
    let search = render(&app, 80);
    assert!(search.contains("Enter Finish search") && !search.contains("b Review build"));
    app.image_artifact_searching = false;
    app.build_environment = BuildEnvironmentState::Unconfigured;
    let offline = render(&app, 80);
    assert!(offline.contains("Enter Open") && !offline.contains("Select image (2)"));
}
