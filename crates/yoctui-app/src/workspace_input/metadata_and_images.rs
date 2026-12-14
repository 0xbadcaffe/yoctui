pub fn errors_action(app: &App, key: Input) -> Option<Action> {
    if app.error_workspace.viewer.is_some() {
        return match key {
            Input::Esc => Some(Action::CloseErrorLog),
            Input::Up | Input::Char('k') => Some(Action::ScrollErrorLog { delta: -1 }),
            Input::Down | Input::Char('j') => Some(Action::ScrollErrorLog { delta: 1 }),
            Input::PageUp => Some(Action::ScrollErrorLog { delta: -20 }),
            Input::PageDown => Some(Action::ScrollErrorLog { delta: 20 }),
            Input::Home => Some(Action::ScrollErrorLog { delta: isize::MIN }),
            Input::End => Some(Action::ScrollErrorLog { delta: isize::MAX }),
            _ => None,
        };
    }
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(match app.error_workspace.view {
            yoctui_model::ErrorWorkspaceView::Current => Action::SelectError { delta },
            yoctui_model::ErrorWorkspaceView::History => Action::SelectHistoricalError { delta },
        });
    }
    match key {
        Input::Tab => Some(Action::SetErrorWorkspaceView(
            yoctui_model::ErrorWorkspaceView::History,
        )),
        Input::BackTab => Some(Action::SetErrorWorkspaceView(
            yoctui_model::ErrorWorkspaceView::Current,
        )),
        Input::Char('1') => Some(Action::SetErrorWorkspaceView(
            yoctui_model::ErrorWorkspaceView::Current,
        )),
        Input::Char('2') => Some(Action::SetErrorWorkspaceView(
            yoctui_model::ErrorWorkspaceView::History,
        )),
        Input::Up | Input::Char('k') => Some(match app.error_workspace.view {
            yoctui_model::ErrorWorkspaceView::Current => Action::SelectError { delta: -1 },
            yoctui_model::ErrorWorkspaceView::History => Action::SelectHistoricalError { delta: -1 },
        }),
        Input::Down | Input::Char('j') => Some(match app.error_workspace.view {
            yoctui_model::ErrorWorkspaceView::Current => Action::SelectError { delta: 1 },
            yoctui_model::ErrorWorkspaceView::History => Action::SelectHistoricalError { delta: 1 },
        }),
        Input::Enter => Some(Action::OpenSelectedErrorLog),
        Input::Char('l') => Some(Action::JumpToSelectedError),
        Input::Char('o') => Some(Action::OpenSelectedErrorSource),
        Input::Char('d') | Input::Delete => Some(Action::RequestResolvedBuildRemoval),
        _ => None,
    }
}
pub fn dependency_workspace_action(searching: bool, key: Input) -> Option<Action> {
    if searching {
        return match key {
            Input::Char(character) => Some(Action::AppendDependencyGraphQuery(character)),
            Input::Backspace => Some(Action::BackspaceDependencyGraphQuery),
            Input::CtrlU => Some(Action::ClearDependencyGraphQuery),
            Input::Enter | Input::Esc => Some(Action::FinishDependencyGraphSearch),
            _ => None,
        };
    }
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(Action::SelectDependencyGraphNode { delta });
    }
    match key {
        Input::Up | Input::Char('k') => Some(Action::SelectDependencyGraphNode { delta: -1 }),
        Input::Down | Input::Char('j') => Some(Action::SelectDependencyGraphNode { delta: 1 }),
        Input::Enter => Some(Action::OpenSelectedDependencyRecipe),
        Input::Char('o') => Some(Action::OpenSelectedDependencyProvider),
        Input::Alt('l') | Input::Char('L') => Some(Action::OpenSelectedDependencyTaskLog),
        Input::Char('r') => Some(Action::RefreshDependencyGraph),
        Input::Char('/') => Some(Action::BeginDependencyGraphSearch),
        Input::CtrlU => Some(Action::ClearDependencyGraphQuery),
        Input::Char('v') => Some(Action::ToggleDependencyGraphReverse),
        Input::Left | Input::Char('h') => Some(Action::CollapseSelectedDependencyGraphNode),
        Input::Right | Input::Char('l') => Some(Action::ExpandSelectedDependencyGraphNode),
        Input::Char(' ') => Some(Action::ToggleSelectedDependencyGraphNode),
        _ => None,
    }
}
pub fn signature_task_picker_action(key: Input) -> Option<Action> {
    match key {
        Input::Enter => Some(Action::ConfirmSignatureTask),
        Input::Esc => Some(Action::CancelSignatureTaskPicker),
        _ => row_or_page_delta(key).map(|delta| Action::SelectSignatureTask { delta }),
    }
}
pub fn signature_workspace_action(key: Input) -> Option<Action> {
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(Action::SelectSignatureRecord { delta });
    }
    match key {
        Input::Up | Input::Char('k') => Some(Action::SelectSignatureRecord { delta: -1 }),
        Input::Down | Input::Char('j') => Some(Action::SelectSignatureRecord { delta: 1 }),
        Input::Char('1') => Some(Action::SetSelectedSignatureComparisonSide(
            yoctui_model::SignatureComparisonSide::Left,
        )),
        Input::Char('2') => Some(Action::SetSelectedSignatureComparisonSide(
            yoctui_model::SignatureComparisonSide::Right,
        )),
        Input::Char('c') => Some(Action::BeginSignatureComparison),
        Input::Char('r') => Some(Action::RefreshSignatureDump),
        Input::Char('e') => Some(Action::OpenSignatureProvider),
        Input::Esc => Some(Action::LeaveSignatureWorkspace),
        _ => None,
    }
}
pub fn package_workspace_action(searching: bool, key: Input) -> Option<Action> {
    if searching {
        return match key {
            Input::Char(character) => Some(Action::AppendPackageQuery(character)),
            Input::Backspace => Some(Action::BackspacePackageQuery),
            Input::CtrlU => Some(Action::ClearPackageQuery),
            Input::Enter | Input::Esc => Some(Action::FinishPackageSearch),
            _ => None,
        };
    }
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(Action::SelectPackage { delta });
    }
    match key {
        Input::Up | Input::Char('k') => Some(Action::SelectPackage { delta: -1 }),
        Input::Down | Input::Char('j') => Some(Action::SelectPackage { delta: 1 }),
        Input::Enter => Some(Action::BeginSelectedPackageDetail),
        Input::Char('/') => Some(Action::BeginPackageSearch),
        Input::CtrlU => Some(Action::ClearPackageQuery),
        Input::Alt('r') | Input::Char('R') => Some(Action::RefreshPackageInventory),
        Input::Char('c') => Some(Action::CancelPackageOperation),
        Input::Alt('d') | Input::Char('D') => Some(Action::TogglePackageDependencyKind),
        Input::Char('[') => Some(Action::SelectPackageDependency { delta: -1 }),
        Input::Char(']') => Some(Action::SelectPackageDependency { delta: 1 }),
        Input::Char('d') => Some(Action::OpenSelectedPackageDependency),
        Input::Char('u') => Some(Action::BackPackageNavigation),
        Input::Char('o') => Some(Action::OpenSelectedPackageRecipe),
        Input::Char('e') => Some(Action::OpenSelectedPackageProvider),
        _ => None,
    }
}

pub fn images_workspace_action(searching: bool, key: Input) -> Option<Action> {
    images_workspace_action_for_view(searching, yoctui_model::ImagesView::Artifacts, key)
}

pub fn images_view_action(app: &App, key: Input) -> Option<Action> {
    if app.images_view == yoctui_model::ImagesView::RootfsPackages && app.rootfs_package_drilled {
        let page = (yoctui_model::ROOTFS_PIE_SLICES - 1) as isize;
        let delta = match key {
            Input::PageDown => Some(page),
            Input::PageUp => Some(-page),
            Input::Char('h') => Some(-1),
            Input::Char('l') => Some(1),
            _ => collection_scroll_delta(key),
        };
        if let Some(delta) = delta {
            return Some(Action::SelectRootfsPackage { delta });
        }
        if matches!(key, Input::Left | Input::Esc) {
            return Some(Action::CloseRootfsGroup);
        }
        if matches!(key, Input::Enter | Input::Right) {
            return None;
        }
    }
    images_workspace_action_for_view(app.image_artifact_searching, app.images_view, key)
}

pub fn images_workspace_action_for_view(
    searching: bool,
    view: yoctui_model::ImagesView,
    key: Input,
) -> Option<Action> {
    if matches!(key, Input::Tab | Input::BackTab) {
        return Some(Action::ShiftImagesView {
            delta: if key == Input::Tab { 1 } else { -1 },
        });
    }
    if !(view == yoctui_model::ImagesView::Artifacts && searching)
        && let Input::Char(key @ ('1' | '2' | '3' | '4' | '5' | '6')) = key
    {
        let current = yoctui_model::ImagesView::ALL
            .iter()
            .position(|candidate| *candidate == view)
            .unwrap_or(0) as isize;
        let destination = key.to_digit(10).unwrap_or(1) as isize - 1;
        return Some(Action::ShiftImagesView {
            delta: destination - current,
        });
    }
    if view == yoctui_model::ImagesView::RootfsPackages {
        if let Some(delta) = collection_scroll_delta(key) {
            return Some(Action::SelectRootfsGroup { delta });
        }
        return match key {
            Input::Char('h') => Some(Action::SelectRootfsGroup { delta: -1 }),
            Input::Char('l') => Some(Action::SelectRootfsGroup { delta: 1 }),
            Input::Enter | Input::Right => Some(Action::ZoomRootfsGroup),
            Input::Char('r') | Input::Alt('r') | Input::Char('R') => Some(Action::RefreshRootfsComposition),
            _ => None,
        };
    }
    if view == yoctui_model::ImagesView::RootfsFilesystem {
        if let Some(delta) = collection_scroll_delta(key) {
            return Some(Action::SelectRootfsEntry { delta });
        }
        return match key {
            Input::Up | Input::Char('k') => Some(Action::SelectRootfsEntry { delta: -1 }),
            Input::Down | Input::Char('j') => Some(Action::SelectRootfsEntry { delta: 1 }),
            Input::Enter | Input::Right => Some(Action::BrowseRootfsFilesystem),
            Input::Char('r') | Input::Alt('r') | Input::Char('R') => Some(Action::RefreshRootfsComposition),
            _ => None,
        };
    }
    if view == yoctui_model::ImagesView::UdevRules {
        if let Some(delta) = collection_scroll_delta(key) {
            return Some(Action::SelectRootfsUdevRule { delta });
        }
        return match key {
            Input::Char('[') => Some(Action::ScrollRootfsUdevPreview { delta: -1 }),
            Input::Char(']') => Some(Action::ScrollRootfsUdevPreview { delta: 1 }),
            Input::Enter | Input::Char('e') => Some(Action::EditSelectedRootfsSystemFile),
            Input::Right => Some(Action::BrowseRootfsFilesystem),
            Input::Char('r') | Input::Alt('r') | Input::Char('R') => Some(Action::RefreshRootfsComposition),
            _ => None,
        };
    }
    if view == yoctui_model::ImagesView::SystemdServices {
        if let Some(delta) = collection_scroll_delta(key) {
            return Some(Action::SelectRootfsSystemdService { delta });
        }
        return match key {
            Input::Up | Input::Char('k') => Some(Action::SelectRootfsSystemdService { delta: -1 }),
            Input::Down | Input::Char('j') => Some(Action::SelectRootfsSystemdService { delta: 1 }),
            Input::Enter | Input::Char('e') => Some(Action::EditSelectedRootfsSystemFile),
            Input::Right => Some(Action::BrowseRootfsFilesystem),
            Input::Char('r') | Input::Alt('r') | Input::Char('R') => Some(Action::RefreshRootfsComposition),
            _ => None,
        };
    }
    if view == yoctui_model::ImagesView::SystemDbus {
        if let Some(delta) = collection_scroll_delta(key) {
            return Some(Action::SelectRootfsDbusService { delta });
        }
        return match key {
            Input::Up | Input::Char('k') => Some(Action::SelectRootfsDbusService { delta: -1 }),
            Input::Down | Input::Char('j') => Some(Action::SelectRootfsDbusService { delta: 1 }),
            Input::Enter | Input::Char('e') => Some(Action::EditSelectedRootfsSystemFile),
            Input::Right => Some(Action::BrowseRootfsFilesystem),
            Input::Char('r') | Input::Alt('r') | Input::Char('R') => Some(Action::RefreshRootfsComposition),
            _ => None,
        };
    }
    if searching {
        return match key {
            Input::Char(character) => Some(Action::AppendImageArtifactQuery(character)),
            Input::Backspace => Some(Action::BackspaceImageArtifactQuery),
            Input::CtrlU => Some(Action::ClearImageArtifactQuery),
            Input::Enter | Input::Esc => Some(Action::FinishImageArtifactSearch),
            _ => None,
        };
    }
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(Action::SelectImageArtifact { delta });
    }
    match key {
        Input::Up | Input::Char('k') => Some(Action::SelectImageArtifact { delta: -1 }),
        Input::Down | Input::Char('j') => Some(Action::SelectImageArtifact { delta: 1 }),
        Input::Char('/') => Some(Action::BeginImageArtifactSearch),
        Input::CtrlU => Some(Action::ClearImageArtifactQuery),
        Input::Alt('r') | Input::Char('R') => Some(Action::RefreshImageArtifactInventory),
        Input::Char('c') => Some(Action::CancelImageArtifactOperation),
        Input::Char('b') => Some(Action::BeginSelectedImageArtifactBuild),
        Input::Alt('t') | Input::Char('T') => Some(Action::BeginSelectedImageConsole),
        Input::Alt('q') | Input::Char('Q') => Some(Action::BeginSelectedQemuLaunch),
        Input::Alt('w') | Input::Char('W') => Some(Action::BeginSelectedWicCreate),
        Input::Alt('d') | Input::Char('D') => Some(Action::BeginSelectedWicDeviceWrite),
        Input::Char('x') => Some(Action::BeginActiveImageRuntimeCancellation),
        Input::Char('[') => Some(Action::SelectWicOutput { delta: -1 }),
        Input::Char(']') => Some(Action::SelectWicOutput { delta: 1 }),
        Input::Alt('o') | Input::Char('O') => Some(Action::OpenSelectedWicOutput),
        Input::Enter | Input::Char('o') | Input::Char('e') => Some(Action::OpenSelectedImageArtifact),
        Input::Char('v') => Some(Action::ShiftImagesView { delta: 2 }),
        Input::Char('m') => Some(Action::OpenSelectedImageArtifactAssociation(
            yoctui_model::ImageArtifactAssociation::Manifest,
        )),
        Input::Char('l') => Some(Action::OpenSelectedImageArtifactAssociation(
            yoctui_model::ImageArtifactAssociation::License,
        )),
        Input::Char('s') => Some(Action::OpenSelectedImageArtifactAssociation(
            yoctui_model::ImageArtifactAssociation::Spdx,
        )),
        Input::Char('w') => Some(Action::OpenSelectedImageArtifactAssociation(
            yoctui_model::ImageArtifactAssociation::Wic,
        )),
        Input::Char('p') => Some(Action::BeginSelectedRootfsComposition),
        _ => None,
    }
}
