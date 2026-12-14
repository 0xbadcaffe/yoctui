use super::*;

#[test]
fn ux_rootfs_packages_pair_wide_pie_with_exact_table_and_accessible_fallbacks() {
    let mut app = ux_rootfs_ui_app();
    app.images_view = ImagesView::RootfsPackages;
    let wide = rendered_text(&app, 200, 60);
    let original = app.rootfs_composition.clone();
    app.rootfs_composition = RootfsCompositionState::LoadingDetails {
        request: original.request().unwrap().clone(),
        composition: original.composition().unwrap().clone(),
        limitations: vec!["Filesystem details are still loading.".into()],
    };
    let preview = rendered_text(&app, 200, 60);
    assert!(preview.contains("Rootfs packages · installed bytes"), "{preview}");
    assert!(preview.contains("Exact bytes"), "{preview}");
    assert!(preview.contains("loading filesystem details"), "{preview}");
    app.rootfs_composition = original;
    assert!(wide.contains("Rootfs packages · installed bytes"), "{wide}");
    assert!(wide.contains("Exact bytes"), "{wide}");
    assert!(wide.contains("Other"), "{wide}");
    assert!(wide.contains("Other membership"), "{wide}");
    assert!(wide.contains("remains inspectable"), "{wide}");
    assert!(wide.contains("56320"), "{wide}");
    assert!(wide.contains("exact bytes"), "{wide}");
    assert!(
        wide.chars()
            .filter(|glyph| ('\u{2801}'..='\u{28ff}').contains(glyph))
            .count()
            > 8,
        "the wide production chart must contain Braille cells: {wide}"
    );

    let braille_rows: Vec<Vec<usize>> = wide
        .chars()
        .collect::<Vec<_>>()
        .chunks(200)
        .map(|line| {
            line.iter()
                .copied()
                .enumerate()
                .filter_map(|(x, glyph)| ('\u{2801}'..='\u{28ff}').contains(&glyph).then_some(x))
                .collect()
        })
        .filter(|row: &Vec<usize>| !row.is_empty())
        .collect();
    let left = braille_rows.iter().flatten().min().unwrap();
    let right = braille_rows.iter().flatten().max().unwrap();
    assert!(
        right - left >= 35 && braille_rows.len() >= 16,
        "pie must use its drawing area: {} columns, {} rows",
        right - left + 1,
        braille_rows.len()
    );

    app.theme = Theme::Monochrome;
    app.color_enabled = false;
    for (width, height) in [(100, 30), (80, 24)] {
        let output = rendered_text(&app, width, height);
        assert!(output.contains("Installed-package authority"), "{output}");
        assert!(output.contains("Exact bytes"), "{output}");
        assert!(output.contains("Other"), "{output}");
        assert!(
            !output.contains("Rootfs packages · installed bytes"),
            "{output}"
        );
    }

    app.theme = Theme::DarkPro;
    app.color_enabled = true;
    app.preferences.symbols = SymbolPreference::Ascii;
    let ascii = rendered_text(&app, 100, 30);
    assert!(ascii.contains("Installed-package authority"), "{ascii}");
    assert!(ascii.contains("Exact bytes"), "{ascii}");
    assert!(
        !ascii.contains("Rootfs packages · installed bytes"),
        "{ascii}"
    );
    assert!(
        !ascii
            .chars()
            .any(|glyph| ('\u{2800}'..='\u{28ff}').contains(&glyph)),
        "ASCII fallback must not depend on Braille chart cells: {ascii}"
    );

    app.preferences.symbols = SymbolPreference::Unicode;
    for (width, height) in [(200, 42), (140, 40)] {
        let short_wide = rendered_text(&app, width, height);
        assert!(
            short_wide.contains("Rootfs packages · installed bytes")
                || short_wide.contains("Package pie · bytes"),
            "{short_wide}"
        );
        assert!(short_wide.contains("Exact bytes"), "{short_wide}");
        assert!(
            short_wide.contains("Accessible package selection"),
            "{short_wide}"
        );
        assert!(short_wide.contains("Filesystem tree"), "{short_wide}");
        assert!(
            short_wide
                .chars()
                .filter(|glyph| ('\u{2801}'..='\u{28ff}').contains(glyph))
                .count()
                > 8,
            "an ordinary-height wide workspace must keep the Braille pie beside the exact list: {short_wide}"
        );
    }
}

#[test]
fn concept_rootfs_composition_keeps_chart_table_selection_and_tree_visible() {
    let app = concept_rootfs_app();
    let output = rendered_text_at(&app, 160, 50, literal_now());

    for anchor in [
        "Rootfs packages · installed bytes",
        "Exact composition table",
        "46800000",
        "Other",
        "Accessible package selection",
        "base system group · 90 packages (indeterminate)",
        "base-system-000 · 520000 B · 3 files (checked)",
        "base-system-001 · 520000 B · 4 files (unchecked)",
        "Filesystem ownership (disabled)",
        "partial; Tab for evidence",
        "Filesystem tree: partial",
        "/bin/busybox",
        "Tab drill-down",
        "package ownership is partial",
    ] {
        assert!(output.contains(anchor), "missing {anchor:?}: {output}");
    }
}

#[test]
fn concept_editor_application_menu_composes_focus_validation_and_diff() {
    let mut app = concept_editor_menu_app();
    assert_eq!(app.focus, FocusTarget::Dialog);
    assert_eq!(app.menu.kind, Some(yoctui_model::MenuKind::Application));
    assert!(matches!(app.active_dialog(), Some(Dialog::RecipeEditor(_))));
    // A centered popup may cover editor metadata; validate the underlying
    // editor independently, then check the visible menu and retained rail.
    update(&mut app, Action::CloseMenu);
    let output = rendered_text_at(&app, 160, 50, literal_now());
    for anchor in [
        "Recipe Inspector",
        "Name: bash",
        "File: bash_5.2.bb",
        "Language: BitBake",
        "State: modified",
        "Validation and diff state",
        "Local validation: ✕ line 9: assignment has no value",
        "Diff preview: loaded → buffer",
        "BROKEN_OVERRIDE =",
        "BitBake/compiler output remains authoritative",
        "Ctrl+S save",
        "Ctrl+B build",
        "Tab files",
    ] {
        assert!(output.contains(anchor), "missing {anchor:?}: {output}");
    }
    update(&mut app, Action::OpenApplicationMenu);
    update(&mut app, Action::SelectMenuGroup { delta: 1 });
    let cancel = app.active_menu_items().iter()
        .position(|item| item.action_id.as_str() == "tasks.cancel")
        .unwrap();
    update(&mut app, Action::SelectMenuItem { delta: cancel as isize });
    let output = rendered_text_at(&app, 160, 50, literal_now());
    for anchor in [
        "Yoctui Application Menu", "Build  Actions  Navigate  Config  View",
        "Cancel active build", "No active build is avai",
        "Ctrl+S save", "Ctrl+B build", "Tab files",
    ] {
        assert!(output.contains(anchor), "missing {anchor:?}: {output}");
    }
}

#[test]
fn ux_rootfs_filesystem_tree_and_inspector_preserve_exact_separate_authority() {
    let mut app = ux_rootfs_ui_app();
    app.images_view = ImagesView::RootfsFilesystem;
    for (width, height) in [(160, 50), (100, 30), (80, 24)] {
        let output = rendered_text(&app, width, height);
        assert!(output.contains("Filesystem authority"), "{output}");
        assert!(output.contains("exact bytes"), "{output}");
        assert!(output.contains("symlinks 1"), "{output}");
        assert!(output.contains("special 1"), "{output}");
        assert!(output.contains("IMAGE_ROOTFS directory is unavailable"), "{output}");
    }
    app.focus = FocusTarget::Inspector;
    let inspector = rendered_text(&app, 200, 60);
    assert!(
        inspector.contains("Selected path: /usr/bin/tool"),
        "{inspector}"
    );
    assert!(inspector.contains("Package bytes: 56320"), "{inspector}");
    assert!(inspector.contains("Filesystem bytes: 4100"), "{inspector}");
    assert!(
        inspector.contains("package ownership is partial"),
        "{inspector}"
    );
}

#[test]
fn ux_rootfs_system_tabs_show_offline_service_and_bus_file_evidence() {
    let mut app = ux_rootfs_ui_app();
    let composition = match &mut app.rootfs_composition {
        RootfsCompositionState::Partial { composition, .. } => composition,
        _ => unreachable!(),
    };
    composition.system_inventory =
        yoctui_model::RootfsAuthority::Available(yoctui_model::RootfsSystemInventory {
            udev_rules: Vec::new(),
            systemd_services: vec![yoctui_model::RootfsSystemdService {
                name: "example.service".into(),
                logical_path: yoctui_model::RootfsPathIdentity(
                    "/usr/lib/systemd/system/example.service".into(),
                ),
                host_path: "/build/rootfs/usr/lib/systemd/system/example.service".into(),
                description: Some("Example daemon".into()),
                bus_name: Some("org.example.Daemon".into()),
                enabled_by: vec!["multi-user.target.wants".into()],
                preview: "[Service]\nBusName=org.example.Daemon\n".into(),
                preview_truncated: false,
            }],
            dbus_services: vec![yoctui_model::RootfsDbusService {
                name: "org.example.Daemon".into(),
                logical_path: yoctui_model::RootfsPathIdentity(
                    "/usr/share/dbus-1/system-services/org.example.Daemon.service".into(),
                ),
                host_path:
                    "/build/rootfs/usr/share/dbus-1/system-services/org.example.Daemon.service"
                        .into(),
                exec: Some("/usr/bin/example".into()),
                user: Some("root".into()),
                systemd_service: Some("example.service".into()),
                policy_files: vec![yoctui_model::RootfsPathIdentity(
                    "/usr/share/dbus-1/system.d/example.conf".into(),
                )],
                preview: "[D-BUS Service]\nName=org.example.Daemon\n".into(),
                preview_truncated: false,
            }],
        });
    app.images_view = ImagesView::SystemdServices;
    let systemd = rendered_text(&app, 160, 50);
    assert!(systemd.contains("example.service"), "{systemd}");
    assert!(systemd.contains("Example daemon"), "{systemd}");
    app.images_view = ImagesView::SystemDbus;
    let dbus = rendered_text(&app, 160, 50);
    assert!(dbus.contains("org.example.Daemon"), "{dbus}");
    assert!(dbus.contains("example.service"), "{dbus}");
}

#[test]
fn ux_rootfs_lifecycle_states_are_explicit_without_empty_data_fabrication() {
    let mut app = ux_rootfs_ui_app();
    app.images_view = ImagesView::RootfsPackages;
    let request = app.rootfs_composition.request().unwrap().clone();
    app.rootfs_composition = RootfsCompositionState::Loading {
        request: request.clone(),
    };
    assert!(rendered_text(&app, 100, 30).contains("Loading rootfs composition"));
    app.rootfs_composition = RootfsCompositionState::Unavailable {
        request: request.clone(),
        reason: "IMAGE_ROOTFS was cleaned".into(),
    };
    let unavailable = rendered_text(&app, 100, 30);
    assert!(unavailable.contains("Rootfs composition unavailable"));
    assert!(unavailable.contains("IMAGE_ROOTFS was cleaned"));
    app.rootfs_composition = RootfsCompositionState::Failed {
        request,
        message: "source correlation failed".into(),
    };
    assert!(rendered_text(&app, 100, 30).contains("source correlation failed"));
}

#[test]
fn sdk_workflow_renders_every_inventory_state_and_responsive_selection() {
    let mut app = sdk_workflow_ui_app();
    let request = yoctui_model::SdkArtifactInventoryRequest {
        generation: 2,
        root: "/deploy/sdk".into(),
        machine: "qemux86-64".into(),
    };

    app.sdk_artifacts = SdkArtifactInventoryState::NotLoaded;
    assert!(rendered_text(&app, 100, 25).contains("not loaded"));
    app.sdk_artifacts = SdkArtifactInventoryState::Loading {
        request: request.clone(),
    };
    assert!(rendered_text(&app, 100, 25).contains("generation 2"));
    app.sdk_artifacts = SdkArtifactInventoryState::AvailableEmpty {
        request: request.clone(),
    };
    assert!(rendered_text(&app, 100, 25).contains("No SDK artifacts were found"));
    app.sdk_artifacts = SdkArtifactInventoryState::Failed {
        request: request.clone(),
        message: "permission denied".into(),
    };
    assert!(rendered_text(&app, 100, 25).contains("permission denied"));

    app = sdk_workflow_ui_app();
    app.sdk_artifact_query = "missing".into();
    assert!(rendered_text(&app, 100, 25).contains("No SDK artifacts match"));
    app.sdk_artifact_query.clear();
    app.sdk_artifact_searching = true;
    let artifact = app.selected_sdk_artifact().unwrap().clone();
    app.sdk_artifacts = SdkArtifactInventoryState::Partial {
        request,
        artifacts: vec![artifact],
        limitations: vec!["one SDK symlink was not followed".into()],
    };
    app.focus = FocusTarget::Inspector;
    for (width, height, theme, color) in [
        (80, 24, Theme::Monochrome, false),
        (100, 30, Theme::WhiteClassic, true),
        (160, 40, Theme::MatrixGreen, true),
    ] {
        app.theme = theme;
        app.color_enabled = color;
        let output = rendered_text(&app, width, height);
        assert!(output.contains("SDK"), "{output}");
        if width == 160 {
            assert!(output.contains("Host tuple"), "{output}");
            assert!(output.contains("x86_64-pokysdk-linux"), "{output}");
            assert!(output.contains("Published: unavailable"), "{output}");
            assert!(
                output.contains("one SDK symlink was not followed"),
                "{output}"
            );
        }
    }
    for (theme, color) in [
        (Theme::DarkPro, true),
        (Theme::WhiteClassic, true),
        (Theme::MatrixGreen, true),
        (Theme::HighContrast, true),
        (Theme::Monochrome, true),
        (Theme::DarkPro, false),
    ] {
        app.theme = theme;
        app.color_enabled = color;
        let output = rendered_text(&app, 160, 40);
        assert!(output.contains("SDK tool capability"), "{output}");
        assert!(output.contains("Selected artifact"), "{output}");
    }
    app.focus = FocusTarget::Workspace;
    app.color_enabled = false;
    let mut terminal = Terminal::new(TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| render(frame, &app)).unwrap();
    assert!(
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .any(|cell| cell.modifier.contains(Modifier::REVERSED))
    );
    let narrow = rendered_text(&app, 80, 24);
    assert!(narrow.contains("Type query"), "{narrow}");
    assert!(!narrow.contains("c cancel"), "{narrow}");
}

#[test]
fn sdk_workflow_renders_lifecycle_output_and_every_terminal_outcome() {
    let (mut running, id) = sdk_workflow_running_ui_app();
    let _ = update(
        &mut running,
        Action::AppendSdkSessionOutput {
            id,
            stream: yoctui_model::SdkOutputStream::Stderr,
            line: "publication warning".into(),
            truncated: true,
            timestamp: SystemTime::UNIX_EPOCH,
        },
    );
    let output = rendered_text(&running, 180, 44);
    assert!(output.contains("Status: running"), "{output}");
    assert!(
        output.contains("[stderr] publication warning [truncated]"),
        "{output}"
    );

    let mut succeeded = running.clone();
    let _ = update(
        &mut succeeded,
        Action::CompleteSdkSession {
            id,
            exit_code: 0,
            artifacts: vec!["/srv/sdk-publish/toolchain.sh".into()],
            finished_at: SystemTime::UNIX_EPOCH,
        },
    );
    assert!(rendered_text(&succeeded, 180, 44).contains("Status: succeeded"));

    let (mut failed, failed_id) = sdk_workflow_running_ui_app();
    let _ = update(
        &mut failed,
        Action::FailSdkSession {
            id: failed_id,
            message: "destination denied".into(),
            exit_code: Some(7),
            finished_at: SystemTime::UNIX_EPOCH,
        },
    );
    let output = rendered_text(&failed, 180, 44);
    assert!(output.contains("Status: failed"), "{output}");
    assert!(output.contains("destination denied"), "{output}");

    let (mut lost, lost_id) = sdk_workflow_running_ui_app();
    let _ = update(
        &mut lost,
        Action::LoseSdkSession {
            id: lost_id,
            message: "runner channel lost".into(),
            finished_at: SystemTime::UNIX_EPOCH,
        },
    );
    assert!(rendered_text(&lost, 180, 44).contains("Status: lost"));

    let (mut cancelled, cancelled_id) = sdk_workflow_running_ui_app();
    let _ = update(&mut cancelled, Action::BeginActiveSdkSessionCancellation);
    let _ = update(&mut cancelled, Action::ConfirmSdkSessionCancellation);
    let _ = update(
        &mut cancelled,
        Action::CancelSdkSession {
            id: cancelled_id,
            exit_code: Some(130),
            finished_at: SystemTime::UNIX_EPOCH,
        },
    );
    assert!(rendered_text(&cancelled, 180, 44).contains("Status: cancelled"));
}

#[test]
fn rootfs_inner_pie_grows_then_remains_selectable_in_text_mode() {
    let mut app = concept_rootfs_app();
    update(&mut app, Action::ZoomRootfsGroup);
    let frame = rendered_text_at(&app, 160, 50, literal_now());
    assert!(frame.contains("base system · Package pie"), "{frame}");
    assert!(frame.contains("base-system-000"), "{frame}");
    assert!(frame.contains("Other packages"), "{frame}");
    for _ in 0..6 {
        update(&mut app, Action::Tick);
    }
    let settled = rendered_text_at(&app, 160, 50, literal_now());
    let pie_dots = |text: &str| {
        text.chars()
            .filter(|glyph| ('\u{2801}'..='\u{28ff}').contains(glyph)).count()
    };
    assert!(pie_dots(&settled) > pie_dots(&frame));
    assert!(settled.contains("Packages 1–7/90"), "{settled}");
    assert!(settled.contains("‹ Back"), "{settled}");
    assert!(settled.contains("▸A base-system-000"), "{settled}");
    app.reduced_motion = true;
    update(&mut app, Action::SelectRootfsPackage { delta: 7 });
    let remaining = rendered_text_at(&app, 160, 50, literal_now());
    assert!(remaining.contains("Packages 8–14/90"), "{remaining}");
    assert!(remaining.contains("remaining"), "{remaining}");
    assert!(remaining.contains("1.20%"), "{remaining}");
    assert!(remaining.contains("1.11% of category"), "{remaining}");
    assert!(remaining.contains("▸A base-system-007"), "{remaining}");
    update(&mut app, Action::SelectRootfsPackage { delta: -7 });
    assert_eq!(rendered_text_at(&app, 160, 50, literal_now()), settled);
    app.color_enabled = false;
    let text = rendered_text_at(&app, 80, 24, literal_now());
    assert!(text.contains("base-system-000"));
    assert!(text.contains("Exact bytes"));
}
