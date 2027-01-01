use crate::{
    Input, bitbake_setup_action, focus_action_for_app, hardware_workspace_action,
    saved_build_workspace_action, workspace_collection_action,
};
use yoctui_model::*;

fn workspace(screen: Screen) -> App {
    let mut app = App::new(20, 2000);
    app.screen = screen;
    app.focus = FocusTarget::Workspace;
    app
}

fn left(app: &mut App) {
    let key = Input::Left;
    let action = saved_build_workspace_action(app, key)
        .or_else(|| focus_action_for_app(app, key))
        .or_else(|| bitbake_setup_action(app, key))
        .or_else(|| {
            (app.screen == Screen::Hardware)
                .then(|| hardware_workspace_action(app, key))
                .flatten()
        })
        .unwrap_or_else(|| panic!("unhandled Left on {:?}", app.screen));
    update(app, action);
}

fn walk<T: Copy + std::fmt::Debug + PartialEq>(
    mut app: App,
    tabs: &[T],
    current: impl Fn(&App) -> T,
) {
    let selection = app.navigator_selection;
    for tab in tabs.iter().rev() {
        assert_eq!(current(&app), *tab, "{:?}", app.screen);
        assert_eq!(app.focus, FocusTarget::Workspace, "{:?}", app.screen);
        left(&mut app);
    }
    assert_eq!(current(&app), tabs[0], "{:?}", app.screen);
    assert_eq!(app.focus, FocusTarget::Navigator, "{:?}", app.screen);
    assert_eq!(app.navigator_selection, selection);
}

#[test]
fn insights_right_through_all_tabs_then_left_to_navigator() {
    let mut app = workspace(Screen::Insights);
    for tab in OverviewView::ALL.iter().skip(1) {
        let action = focus_action_for_app(&app, Input::Right)
            .or_else(|| workspace_collection_action(&app, Input::Right))
            .unwrap();
        update(&mut app, action);
        assert_eq!(app.overview_view, *tab);
    }
    assert_eq!(
        focus_action_for_app(&app, Input::Esc),
        Some(Action::Focus(FocusTarget::Navigator))
    );
    walk(app, &OverviewView::ALL, |app| app.overview_view);
}

#[test]
fn previous_tab_preserves_workspace_until_the_first_tab() {
    let mut app = workspace(Screen::Kernel);
    app.kernel_debug.visible = true;
    walk(app, &[1, 2, 3], |a| {
        if a.kernel_debug.visible {
            3
        } else if a.kernel.view == PlatformView::DeviceTrees {
            2
        } else {
            1
        }
    });
    let mut app = workspace(Screen::Firmware);
    app.firmware.view = PlatformView::DeviceTrees;
    walk(
        app,
        &[PlatformView::Configuration, PlatformView::DeviceTrees],
        |a| a.firmware.view,
    );
    let mut app = workspace(Screen::BuildEnvironment);
    app.bitbake_setup.management.visible = true;
    walk(app, &[1, 2, 3], |a| {
        if a.bitbake_setup.management.visible {
            3
        } else if a.bitbake_setup.catalogue {
            2
        } else {
            1
        }
    });
    let mut app = workspace(Screen::Errors);
    app.error_workspace.view = ErrorWorkspaceView::History;
    walk(
        app,
        &[ErrorWorkspaceView::Current, ErrorWorkspaceView::History],
        |a| a.error_workspace.view,
    );
    let mut app = workspace(Screen::Logs);
    app.log_workspace_view = LogWorkspaceView::Yoctui;
    walk(
        app,
        &[LogWorkspaceView::BitBake, LogWorkspaceView::Yoctui],
        |a| a.log_workspace_view,
    );
    let mut app = workspace(Screen::Security);
    app.security.view = SecurityView::Sbom;
    walk(app, &[SecurityView::Cves, SecurityView::Sbom], |a| {
        a.security.view
    });
    let mut app = workspace(Screen::Qa);
    app.qa.view = QaView::LayerQa;
    walk(app, &[QaView::RecipeKernel, QaView::LayerQa], |a| a.qa.view);
    let mut app = workspace(Screen::Testing);
    app.test_view = TestWorkspaceView::Comparison;
    walk(
        app,
        &[
            TestWorkspaceView::Launches,
            TestWorkspaceView::Results,
            TestWorkspaceView::Comparison,
        ],
        |a| a.test_view,
    );
    let mut app = workspace(Screen::Maintenance);
    app.maintenance.view = MaintenanceView::Integrations;
    walk(app, &[0, 1, 2, 3], |a| a.maintenance.view.index());
    let mut app = workspace(Screen::BuildHistory);
    app.saved_builds.browsing = true;
    app.saved_builds.view = Some(SavedBuildView::Errors);
    walk(
        app,
        &[
            SavedBuildView::Summary,
            SavedBuildView::Logs,
            SavedBuildView::Tasks,
            SavedBuildView::Errors,
        ],
        |a| a.saved_builds.view.unwrap(),
    );
    let mut app = workspace(Screen::Hardware);
    app.hardware.category = HardwareCategory::Other;
    walk(app, &HardwareCategory::ALL, |a| a.hardware.category);
    use CompatibilityUiFilter as Filter;
    let mut app = workspace(Screen::Compatibility);
    app.compatibility_ui.filter = Filter::Attention;
    walk(
        app,
        &[
            Filter::All,
            Filter::Available,
            Filter::Limited,
            Filter::Unavailable,
            Filter::Attention,
        ],
        |a| a.compatibility_ui.filter,
    );
}

#[test]
fn left_walks_all_image_views_with_selected_image() {
    let mut app = workspace(Screen::Images);
    app.images_view = ImagesView::UdevRules;
    app.workspace.recipes.push(Recipe {
        name: "image".into(),
        ..Default::default()
    });
    app.image_artifact_selection = Some(ImageArtifactIdentity {
        image: "image".into(),
        machine: "qemu".into(),
        path: "/build/image.ext4".into(),
    });
    app.image_artifacts = ImageArtifactInventoryState::Available {
        request: ImageArtifactRequest {
            generation: 1,
            machine: "qemu".into(),
        },
        inventory: ImageArtifactInventory {
            machine: "qemu".into(),
            deploy_directory: ImageArtifactField::Available("/build".into()),
            artifacts: Vec::new(),
        },
    };
    walk(app, &ImagesView::ALL, |a| a.images_view);
}

#[test]
fn search_inspector_and_zoom_keep_their_own_escape_behavior() {
    let mut app = workspace(Screen::Security);
    app.security.view = SecurityView::Sbom;
    app.security.searching = true;
    assert_eq!(focus_action_for_app(&app, Input::Left), None);
    assert_eq!(focus_action_for_app(&app, Input::Esc), None);
    app.security.searching = false;
    app.focus = FocusTarget::Inspector;
    assert_eq!(
        focus_action_for_app(&app, Input::Left),
        Some(Action::Focus(FocusTarget::Navigator))
    );
    app.focus = FocusTarget::Workspace;
    app.zoomed_pane = Some(FocusTarget::Workspace);
    left(&mut app);
    assert_eq!(app.security.view, SecurityView::Cves);
    assert_eq!(app.zoomed_pane, Some(FocusTarget::Workspace));
    assert_eq!(
        focus_action_for_app(&app, Input::Esc),
        Some(Action::TogglePaneZoom)
    );
}
