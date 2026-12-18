pub(crate) fn workspace_tab_click(
    app: &yoctui_model::App,
    area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    if mouse.row != area.y.saturating_add(1) || mouse.column <= area.x {
        return None;
    }
    let column = mouse.column - area.x - 1;
    match app.screen {
        Screen::Images => image_tab_at_column(area.width.saturating_sub(2), column).and_then(|view| {
            (view != app.images_view).then(|| {
                let current = yoctui_model::ImagesView::ALL
                    .iter()
                    .position(|candidate| *candidate == app.images_view)
                    .unwrap_or(0) as isize;
                let destination = yoctui_model::ImagesView::ALL
                    .iter()
                    .position(|candidate| *candidate == view)
                    .unwrap_or(0) as isize;
                Action::ShiftImagesView {
                    delta: destination - current,
                }
            })
        }),
        Screen::Kernel if column < 17 => {
            Some(Action::SetKernelView(yoctui_model::PlatformView::Configuration))
        }
        Screen::Kernel if (20..36).contains(&column) => {
            Some(Action::SetKernelView(yoctui_model::PlatformView::DeviceTrees))
        }
        Screen::Kernel if (39..54).contains(&column) => Some(Action::KernelDebug(yoctui_model::KernelDebugAction::Open)),
        Screen::Firmware if column < 17 => Some(Action::SetFirmwareView(
            yoctui_model::PlatformView::Configuration,
        )),
        Screen::Firmware if (20..36).contains(&column) => Some(Action::SetFirmwareView(
            yoctui_model::PlatformView::DeviceTrees,
        )),
        Screen::Security if column < 6 => (app.security.view != SecurityView::Cves)
            .then_some(Action::Security(SecurityAction::CycleView)),
        Screen::Security if (9..15).contains(&column) => (app.security.view != SecurityView::Sbom)
            .then_some(Action::Security(SecurityAction::CycleView)),
        Screen::Qa if column < 17 => {
            (app.qa.view != QaView::RecipeKernel).then_some(Action::Qa(QaAction::CycleView))
        }
        Screen::Qa if (20..30).contains(&column) => {
            (app.qa.view != QaView::LayerQa).then_some(Action::Qa(QaAction::CycleView))
        }
        Screen::Testing if column < 10 => Some(Action::SelectTestView(TestWorkspaceView::Launches)),
        Screen::Testing if (13..22).contains(&column) => {
            Some(Action::SelectTestView(TestWorkspaceView::Results))
        }
        Screen::Testing if (25..37).contains(&column) => {
            Some(Action::SelectTestView(TestWorkspaceView::Comparison))
        }
        Screen::Logs if column < 16 => (app.log_workspace_view
            != yoctui_model::LogWorkspaceView::BitBake)
            .then_some(Action::CycleLogWorkspaceView),
        Screen::Logs if (18..42).contains(&column) => (app.log_workspace_view
            != yoctui_model::LogWorkspaceView::Yoctui)
            .then_some(Action::CycleLogWorkspaceView),
        _ => None,
    }
}

/// The available width excludes the pane borders. Labels and separators
/// are ASCII or single-cell symbols, shared by the renderer and mouse routing.
pub fn image_tabs(width: u16) -> impl Iterator<Item = (yoctui_model::ImagesView, &'static str, &'static str)> {
    let labels = match width {
        0..55 => ["1 Art", "2 Pkgs", "3 Files", "4 Units", "5 Bus", "6 udev"],
        55..77 => ["1 Artifacts", "2 Packages", "3 Files", "4 systemd", "5 D-Bus", "6 udev"],
        _ => [
            " 1 Artifacts ",
            if width < 88 { " 2 Packages " } else { " 2 Rootfs packages " },
            " 3 Files ", " 4 systemd ", " 5 D-Bus ", " 6 udev ",
        ],
    };
    yoctui_model::ImagesView::ALL.into_iter().zip(labels).map(move |(view, label)| {
        let separator = if view == yoctui_model::ImagesView::UdevRules {
            if width >= 98 { "  Tab switches" } else { "" }
        } else if width < 77 {
            " "
        } else {
            " │ "
        };
        (view, label, separator)
    })
}

fn image_tab_at_column(width: u16, column: u16) -> Option<yoctui_model::ImagesView> {
    let mut start = 0;
    for (view, label, separator) in image_tabs(width) {
        let end = start + label.len() as u16;
        if (start..end).contains(&column) {
            return Some(view);
        }
        start = end + separator.chars().count() as u16;
    }
    None
}

pub(crate) fn package_row_click(
    app: &yoctui_model::App,
    area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    let visible = app.filtered_packages();
    let selected = visible
        .iter()
        .position(|package| app.package_selection.as_ref() == Some(&package.identity))
        .unwrap_or(0);
    let limitation_rows = matches!(
        app.package_inventory,
        yoctui_model::PackageInventoryState::Partial { .. }
    ) && area.height >= 11;
    let capacity = usize::from(area.height.saturating_sub(if limitation_rows { 8 } else { 4 }))
        .max(1);
    collection_row_delta(area, mouse, 3, capacity, visible.len(), selected)
        .map(|delta| Action::SelectPackage { delta })
}

pub(crate) fn image_artifact_row_click(
    app: &yoctui_model::App,
    area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    if app.images_view != yoctui_model::ImagesView::Artifacts {
        return None;
    }
    let visible = app.filtered_image_artifacts();
    let selected = visible
        .iter()
        .position(|artifact| app.image_artifact_selection.as_ref() == Some(&artifact.identity))
        .unwrap_or(0);
    let capacity = usize::from(area.height.saturating_sub(7)).max(1);
    collection_row_delta(area, mouse, 6, capacity, visible.len(), selected)
        .map(|delta| Action::SelectImageArtifact { delta })
}

fn collection_row_delta(
    area: MouseRect,
    mouse: MouseInput,
    first_row_offset: u16,
    capacity: usize,
    total: usize,
    selected: usize,
) -> Option<isize> {
    let first_row = area.y.saturating_add(first_row_offset);
    if mouse.row < first_row || mouse.row >= first_row.saturating_add(capacity as u16) {
        return None;
    }
    let viewport = yoctui_model::centered_viewport_range(Some(selected), total, capacity);
    let clicked = viewport.start + usize::from(mouse.row - first_row);
    (clicked < total).then_some(clicked as isize - selected as isize)
}

/// Shared table, log and history allocation for rendering and mouse hit testing.
pub fn task_workspace_panel_heights(height: u16) -> [u16; 3] {
    if height >= 27 {
        let table = (u32::from(height) * 56 / 100) as u16;
        let log = (u32::from(height) * 24 / 100) as u16;
        [table, log, height - table - log]
    } else if height >= 20 {
        let log = height * 38 / 100;
        [height - log, log, 0]
    } else {
        [height, 0, 0]
    }
}

/// Width of the log pane when the workspace can fit a table and a preview side by side.
pub fn task_workspace_log_width(width: u16, height: u16) -> u16 {
    if width >= 152 && height >= 27 {
        (width / 4).clamp(34, 48)
    } else {
        0
    }
}

pub(crate) fn task_row_click(
    app: &yoctui_model::App,
    mut area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    if app.offline_notice().is_some() {
        area.y = area.y.saturating_add(2);
        area.height = area.height.saturating_sub(2);
    }
    let [mut table_height, log_height, _] = task_workspace_panel_heights(area.height);
    if app.screen == Screen::Tasks {
        let log_width = task_workspace_log_width(area.width, area.height);
        if log_width > 0 {
            if mouse.column >= area.right() - log_width - 1 {
                return None;
            }
            table_height += log_height;
        }
    }
    let summary_height = if app.screen == Screen::Dashboard {
        4
    } else {
        2
    };
    let first_row = area.y.saturating_add(summary_height + 2);
    let visible_rows = usize::from(table_height.saturating_sub(summary_height + 3));
    if mouse.row < first_row || mouse.row >= first_row.saturating_add(visible_rows as u16) {
        return None;
    }
    let rows = app.visible_task_row_refs_at(SystemTime::now());
    let selected = app.task_progress_scroll.min(rows.len().saturating_sub(1));
    let viewport_start = selected
        .saturating_sub(visible_rows / 2)
        .min(rows.len().saturating_sub(visible_rows));
    let clicked = viewport_start + usize::from(mouse.row - first_row);
    (clicked < rows.len()).then_some(Action::ScrollBuildTasks {
        delta: clicked as isize - app.task_progress_scroll as isize,
    })
}

pub(crate) fn dependency_row_click(
    app: &yoctui_model::App,
    area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    let graph = app.dependency_graph.graph()?;
    let anchor = app.dependency_graph_anchor.as_ref().unwrap_or(&graph.root);
    let projection = graph.project(
        anchor,
        app.dependency_graph_reverse,
        &app.dependency_graph_query,
        &app.dependency_graph_collapsed,
        64,
        8_192,
    );
    let first_row = area.y.saturating_add(2);
    let visible_rows = usize::from(area.height.saturating_sub(3)).max(1);
    if mouse.row < first_row || mouse.row >= first_row.saturating_add(visible_rows as u16) {
        return None;
    }
    let selected = app
        .dependency_graph_selection
        .as_ref()
        .and_then(|identity| projection.rows.iter().position(|row| &row.id == identity))
        .unwrap_or(0);
    let viewport_start = selected.saturating_add(1).saturating_sub(visible_rows);
    let clicked = viewport_start + usize::from(mouse.row - first_row);
    projection
        .rows
        .get(clicked)
        .map(|row| Action::SelectDependencyGraphNodeAt {
            identity: row.id.clone(),
        })
}

pub(crate) fn terminal_session_mouse_action(
    mouse: MouseInput,
    app: &yoctui_model::App,
    shell: MouseRect,
) -> Option<Action> {
    if !shell.contains(mouse) {
        return None;
    }
    if app.terminal_browser_visible() {
        return match mouse.kind {
            MouseKind::ScrollUp => Some(Action::SelectPtySession { delta: -1 }),
            MouseKind::ScrollDown => Some(Action::SelectPtySession { delta: 1 }),
            MouseKind::Down if mouse.row >= shell.y.saturating_add(2) && mouse.row < shell.bottom().saturating_sub(1) => {
                let indexes = app.terminal_browser_indexes();
                let selected = indexes.iter().position(|index| Some(*index) == app.selected_terminal_index()).unwrap_or(0);
                let range = yoctui_model::centered_viewport_range(Some(selected), indexes.len(), usize::from(shell.height.saturating_sub(3)).max(1));
                let index = *indexes.get(range.start + usize::from(mouse.row - shell.y - 2))?;
                if app.focus == FocusTarget::Workspace && Some(index) == app.selected_terminal_index() {
                    Some(Action::TerminalTakeControl)
                } else {
                    Some(Action::SelectPtyPane { pane: app.pane_layout.focused, index })
                }
            }
            MouseKind::Down => Some(Action::Focus(FocusTarget::Workspace)),
            _ => None,
        };
    }
    let header = if app.platform_menuconfig_visible() { 4 } else { 1 };
    let shell = MouseRect {
        y: shell.y + header,
        height: shell.height.saturating_sub(header),
        ..shell
    };
    if !shell.contains(mouse) {
        return None;
    }
    match mouse.kind {
        MouseKind::Down => {
            let mut leaves = Vec::new();
            if app.platform_menuconfig_visible() || app.terminal.single_session {
                leaves.push((shell, app.pane_layout.focused));
            } else {
                collect_terminal_mouse_panes(&app.pane_layout.root, shell, &mut leaves);
            }
            let pane_count = leaves.len();
            leaves
                .into_iter()
                .enumerate()
                .find_map(|(index, (area, pane))| {
                    let session_index = app.terminal_pane_session_index(pane, index, pane_count)?;
                    (session_index < app.daemon.pty_sessions.len() && area.contains(mouse))
                        .then_some(Action::SelectPtyPane {
                            pane,
                            index: session_index,
                        })
                })
        }
        MouseKind::ContextDown => None,
        MouseKind::Drag if app.terminal.single_session => None,
        MouseKind::Drag => terminal_resize_action(mouse, app, shell),
        MouseKind::ScrollUp => Some(Action::SelectPtySession { delta: -1 }),
        MouseKind::ScrollDown => Some(Action::SelectPtySession { delta: 1 }),
        MouseKind::Up => None,
    }
}

pub(crate) fn collect_terminal_mouse_panes(
    node: &yoctui_model::PaneNode,
    area: MouseRect,
    output: &mut Vec<(MouseRect, yoctui_model::PaneId)>,
) {
    match node {
        yoctui_model::PaneNode::Leaf { id } => output.push((area, *id)),
        yoctui_model::PaneNode::Split {
            axis,
            ratio_per_mille,
            first,
            second,
        } => {
            let (first_area, second_area) = split_mouse_rect(area, *axis, *ratio_per_mille);
            collect_terminal_mouse_panes(first, first_area, output);
            collect_terminal_mouse_panes(second, second_area, output);
        }
    }
}

pub(crate) fn split_mouse_rect(
    area: MouseRect,
    axis: SplitAxis,
    ratio_per_mille: u16,
) -> (MouseRect, MouseRect) {
    let ratio = f32::from(ratio_per_mille) / 1000.0;
    match axis {
        SplitAxis::Horizontal => {
            let first_width = ((f32::from(area.width) * ratio) as u16)
                .max(1)
                .min(area.width.saturating_sub(1));
            (
                MouseRect {
                    width: first_width,
                    ..area
                },
                MouseRect {
                    x: area.x + first_width,
                    width: area.width - first_width,
                    ..area
                },
            )
        }
        SplitAxis::Vertical => {
            let first_height = ((f32::from(area.height) * ratio) as u16)
                .max(1)
                .min(area.height.saturating_sub(1));
            (
                MouseRect {
                    height: first_height,
                    ..area
                },
                MouseRect {
                    y: area.y + first_height,
                    height: area.height - first_height,
                    ..area
                },
            )
        }
    }
}

pub(crate) fn terminal_resize_action(
    mouse: MouseInput,
    app: &yoctui_model::App,
    shell: MouseRect,
) -> Option<Action> {
    let (axis, ratio, area) =
        focused_split_geometry(&app.pane_layout.root, app.pane_layout.focused, shell)?;
    let desired = match axis {
        SplitAxis::Horizontal => {
            u32::from(mouse.column.saturating_sub(area.x)).saturating_mul(1000)
                / u32::from(area.width.max(1))
        }
        SplitAxis::Vertical => {
            u32::from(mouse.row.saturating_sub(area.y)).saturating_mul(1000)
                / u32::from(area.height.max(1))
        }
    }
    .clamp(100, 900) as i16;
    let delta = desired - ratio as i16;
    (delta != 0).then_some(Action::ResizeFocusedPane {
        delta_per_mille: delta,
    })
}

pub(crate) fn focused_split_geometry(
    node: &yoctui_model::PaneNode,
    focused: yoctui_model::PaneId,
    area: MouseRect,
) -> Option<(SplitAxis, u16, MouseRect)> {
    let yoctui_model::PaneNode::Split {
        axis,
        ratio_per_mille,
        first,
        second,
    } = node
    else {
        return None;
    };
    let (first_area, second_area) = split_mouse_rect(area, *axis, *ratio_per_mille);
    if matches!(first.as_ref(), yoctui_model::PaneNode::Leaf { id } if *id == focused)
        || matches!(second.as_ref(), yoctui_model::PaneNode::Leaf { id } if *id == focused)
    {
        return Some((*axis, *ratio_per_mille, area));
    }
    if pane_node_contains(first, focused) {
        focused_split_geometry(first, focused, first_area)
    } else if pane_node_contains(second, focused) {
        focused_split_geometry(second, focused, second_area)
    } else {
        None
    }
}

pub(crate) fn pane_node_contains(
    node: &yoctui_model::PaneNode,
    pane: yoctui_model::PaneId,
) -> bool {
    match node {
        yoctui_model::PaneNode::Leaf { id } => *id == pane,
        yoctui_model::PaneNode::Split { first, second, .. } => {
            pane_node_contains(first, pane) || pane_node_contains(second, pane)
        }
    }
}
