use super::*;

#[test]
fn rootfs_browser_routes_tree_preview_search_and_images_tabs() {
    use yoctui_model::*;
    let mut app = App::new(20, 2000);
    app.screen = Screen::Images;
    app.images_view = ImagesView::RootfsFilesystem;
    app.focus = FocusTarget::Workspace;
    let image = ImageArtifactIdentity {
        image: "image".into(),
        machine: "qemu".into(),
        path: "/build/image.ext4".into(),
    };
    app.rootfs_composition = RootfsCompositionState::Available {
        request: RootfsCompositionRequest {
            image: image.clone(),
            generation: 1,
        },
        composition: RootfsComposition {
            image,
            root_directory: Some("/build/rootfs".into()),
            installed_packages: RootfsAuthority::Available(Default::default()),
            filesystem_tree: RootfsAuthority::Available(Default::default()),
            system_inventory: RootfsAuthority::Available(Default::default()),
        },
    };
    app.layer_browser = Some(LayerBrowser::new(
        "Rootfs: image".into(),
        "/build/rootfs".into(),
    ));
    assert_eq!(
        rootfs_browser_action(&app, Input::Down),
        Some(Action::SelectLayerBrowserEntry { delta: 1 })
    );
    assert_eq!(
        workspace_collection_action(&app, Input::PageDown),
        Some(Action::SelectLayerBrowserEntry { delta: 10 })
    );
    assert_eq!(
        rootfs_browser_action(&app, Input::Tab),
        Some(Action::ShiftImagesView { delta: 1 })
    );
    assert_eq!(
        rootfs_browser_action(&app, Input::BackTab),
        Some(Action::ShiftImagesView { delta: -1 })
    );
    assert_eq!(
        rootfs_browser_action(&app, Input::Char('1')),
        Some(Action::ShiftImagesView { delta: -2 })
    );
    app.layer_browser.as_mut().unwrap().preview_focused = true;
    assert_eq!(
        rootfs_browser_action(&app, Input::Down),
        Some(Action::ScrollLayerBrowserPreview { delta: 1 })
    );
    assert_eq!(
        rootfs_browser_action(&app, Input::Left),
        Some(Action::FocusLayerBrowserTree)
    );
    app.metadata_searching = true;
    assert_eq!(
        rootfs_browser_action(&app, Input::Char('1')),
        Some(Action::AppendMetadataQuery('1'))
    );
    assert!(workspace_text_input_active(&app));
}

#[test]
fn rootfs_systemd_keys_keep_selection_edit_and_explorer_actions_typed() {
    use yoctui_model::ImagesView;
    for (key, delta) in [
        (Input::Down, 1),
        (Input::Up, -1),
        (Input::Char('j'), 1),
        (Input::Char('k'), -1),
        (Input::PageDown, 10),
        (Input::PageUp, -10),
        (Input::Home, isize::MIN),
        (Input::End, isize::MAX),
    ] {
        assert_eq!(
            images_workspace_action_for_view(false, ImagesView::SystemdServices, key),
            Some(Action::SelectRootfsSystemdService { delta })
        );
    }
    assert_eq!(
        images_workspace_action_for_view(false, ImagesView::SystemdServices, Input::Char('e')),
        Some(Action::EditSelectedRootfsSystemFile)
    );
    assert_eq!(
        images_workspace_action_for_view(false, ImagesView::SystemdServices, Input::Enter),
        Some(Action::EditSelectedRootfsSystemFile)
    );
    for view in [
        ImagesView::SystemdServices,
        ImagesView::SystemDbus,
        ImagesView::UdevRules,
    ] {
        assert_eq!(
            images_workspace_action_for_view(false, view, Input::Enter),
            Some(Action::EditSelectedRootfsSystemFile)
        );
        assert_eq!(
            images_workspace_action_for_view(false, view, Input::Right),
            Some(Action::BrowseRootfsFilesystem)
        );
    }
    let mut app = App::new(20, 2000);
    app.screen = Screen::Images;
    app.images_view = ImagesView::SystemdServices;
    app.focus = FocusTarget::Workspace;
    app.zoomed_pane = Some(FocusTarget::Workspace);
    app.preferences.mouse_enabled = true;
    for (kind, delta) in [(MouseKind::ScrollDown, 1), (MouseKind::ScrollUp, -1)] {
        assert_eq!(
            mouse_action_for_app(
                MouseInput {
                    kind,
                    column: 50,
                    row: 15
                },
                &app,
                100,
                30
            ),
            Some(Action::SelectRootfsSystemdService { delta })
        );
    }
}

#[test]
fn rootfs_chart_slice_opens_package_pie_and_left_unwinds_to_navigator() {
    use yoctui_model::*;
    let mut app = App::new(20, 2000);
    app.screen = Screen::Images;
    app.images_view = ImagesView::RootfsPackages;
    let image = ImageArtifactIdentity {
        image: "image".into(),
        machine: "qemu".into(),
        path: "/build/image.ext4".into(),
    };
    let package = |name: &str, category: &str, bytes| RootfsInstalledPackage {
        identity: PackageIdentity::new(name),
        recipe: None,
        category: category.into(),
        installed_size_bytes: bytes,
        file_count: 1,
    };
    app.rootfs_composition = RootfsCompositionState::Available {
        request: RootfsCompositionRequest {
            image: image.clone(),
            generation: 1,
        },
        composition: RootfsComposition {
            image,
            root_directory: None,
            installed_packages: RootfsAuthority::Available(RootfsPackageInventory {
                packages: vec![
                    package("base", "base", 60),
                    package("doc-a", "docs", 30),
                    package("doc-b", "docs", 10),
                    package("empty-a", "empty", 0),
                    package("empty-b", "empty", 0),
                ],
            }),
            filesystem_tree: RootfsAuthority::Available(Default::default()),
            system_inventory: RootfsAuthority::Available(Default::default()),
        },
    };
    app.rootfs_group_selection = Some(RootfsGroupIdentity::Category("base".into()));
    let [navigator, workspace, _] = workbench_pane_widths(&app, 160, 50);
    let layout = rootfs_chart_layout(&app, workspace - 2, 39).unwrap();
    let click = MouseInput {
        kind: MouseKind::Down,
        column: navigator + 2 + (layout.chart_width - 2) / 2 - 5,
        row: 8 + (layout.chart_height - 2) / 2,
    };
    let action = mouse_action_for_app(click, &app, 160, 50).unwrap();
    assert_eq!(action, Action::SelectRootfsGroup { delta: 1 });
    update(&mut app, action);
    assert_eq!(app.focus, FocusTarget::Workspace);
    let action = mouse_action_for_app(click, &app, 160, 50).unwrap();
    assert_eq!(action, Action::ZoomRootfsGroup);
    update(&mut app, action);
    assert_eq!(
        app.rootfs_package_selection,
        Some(PackageIdentity::new("doc-a"))
    );
    assert!(rootfs_chart_inset(&app, layout.chart_height) > 0);
    update(&mut app, Action::Tick);
    assert_eq!(app.rootfs_pie_frames, 5);
    let action = images_view_action(&app, Input::PageDown).unwrap();
    update(&mut app, action);
    assert_eq!(
        app.rootfs_package_selection,
        Some(PackageIdentity::new("doc-b"))
    );
    let action = focus_action_for_app(&app, Input::Left).unwrap();
    assert_eq!(action, Action::CloseRootfsGroup);
    update(&mut app, action);
    let action = focus_action_for_app(&app, Input::Left).unwrap();
    update(&mut app, action);
    assert_eq!(app.focus, FocusTarget::Navigator);

    update(&mut app, Action::SelectRootfsGroup { delta: 1 });
    update(&mut app, Action::ZoomRootfsGroup);
    assert_eq!(
        app.rootfs_group_selection,
        Some(RootfsGroupIdentity::Category("empty".into()))
    );
    let table_click = MouseInput {
        kind: MouseKind::Down,
        column: navigator + 2 + layout.chart_width,
        row: 10,
    };
    let action = mouse_action_for_app(table_click, &app, 160, 50);
    assert_eq!(action, Some(Action::SelectRootfsPackage { delta: 1 }));
    update(&mut app, action.unwrap());
    assert_eq!(
        app.rootfs_package_selection,
        Some(PackageIdentity::new("empty-b"))
    );
}
