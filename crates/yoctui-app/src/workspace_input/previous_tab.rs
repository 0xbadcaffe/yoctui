//! Left steps back within the focused workspace before normal pane navigation.
use yoctui_model::{
    Action, App, CompatibilityUiFilter as Filter, ErrorWorkspaceView, FocusTarget,
    HardwareCategory, ImagesView, LogWorkspaceView, MaintenanceAction, MaintenanceView,
    OverviewView, PlatformView, QaAction, QaView, Screen, SecurityAction, SecurityView,
    TestWorkspaceView,
};

pub(super) fn action(app: &App) -> Option<Action> {
    if app.active_dialog().is_some() || app.menu.is_open() || app.command_palette_open {
        return None;
    }
    Some(match app.screen {
        Screen::Insights if app.overview_view != OverviewView::Timeline => {
            Action::ShiftOverviewView { delta: -1 }
        }
        Screen::Images
            if !image_content_owns_left(app) && app.images_view != ImagesView::Artifacts =>
        {
            Action::ShiftImagesView { delta: -1 }
        }
        Screen::Kernel if app.kernel_debug.visible => {
            Action::SetKernelView(PlatformView::DeviceTrees)
        }
        Screen::Kernel if app.kernel.view == PlatformView::DeviceTrees => {
            Action::SetKernelView(PlatformView::Configuration)
        }
        Screen::Firmware if app.firmware.view == PlatformView::DeviceTrees => {
            Action::SetFirmwareView(PlatformView::Configuration)
        }
        Screen::Errors
            if app.error_workspace.viewer.is_none()
                && app.error_workspace.view == ErrorWorkspaceView::History =>
        {
            Action::SetErrorWorkspaceView(ErrorWorkspaceView::Current)
        }
        Screen::Logs if app.log_workspace_view == LogWorkspaceView::Yoctui => {
            Action::CycleLogWorkspaceView
        }
        Screen::Testing => Action::SelectTestView(match app.test_view {
            TestWorkspaceView::Comparison => TestWorkspaceView::Results,
            TestWorkspaceView::Results => TestWorkspaceView::Launches,
            TestWorkspaceView::Launches => return None,
        }),
        Screen::Security if app.security.view == SecurityView::Sbom => {
            Action::Security(SecurityAction::CycleView)
        }
        Screen::Qa if app.qa.view == QaView::LayerQa => Action::Qa(QaAction::CycleView),
        Screen::Maintenance if app.maintenance.view != MaintenanceView::Sstate => {
            Action::Maintenance(MaintenanceAction::CycleView { backwards: true })
        }
        Screen::Compatibility => {
            Action::SetCompatibilityFilter(match app.compatibility_ui.filter {
                Filter::Attention => Filter::Unavailable,
                Filter::Unavailable => Filter::Limited,
                Filter::Limited => Filter::Available,
                Filter::Available => Filter::All,
                Filter::All => return None,
            })
        }
        Screen::Hardware
            if app.hardware.category == HardwareCategory::Board
                && app.hardware.viewer.is_none()
                && app.hardware.browser.is_none()
                && !app.hardware.projects.visible
                && app.hardware.removal_pending.is_none() =>
        {
            Action::Focus(FocusTarget::Navigator)
        }
        _ => return None,
    })
}

// Preserve the tree's collapse/parent key until the cursor reaches the top level.
fn image_content_owns_left(app: &App) -> bool {
    match app.images_view {
        ImagesView::RootfsPackages => app.rootfs_package_drilled,
        ImagesView::RootfsFilesystem => app.rootfs_browser().is_some_and(|tree| {
            tree.preview_focused
                || tree.selected_entry().is_some_and(|entry| {
                    tree.expanded.contains(&entry.path)
                        || entry.path.parent() != Some(tree.root.as_path())
                })
        }),
        _ => false,
    }
}
