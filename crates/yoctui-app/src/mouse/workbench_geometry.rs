#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MouseRect {
    pub(crate) x: u16,
    pub(crate) y: u16,
    pub(crate) width: u16,
    pub(crate) height: u16,
}

impl MouseRect {
    pub(crate) fn right(self) -> u16 {
        self.x.saturating_add(self.width)
    }

    pub(crate) fn bottom(self) -> u16 {
        self.y.saturating_add(self.height)
    }

    pub(crate) fn contains(self, mouse: MouseInput) -> bool {
        mouse.column >= self.x
            && mouse.column < self.right()
            && mouse.row >= self.y
            && mouse.row < self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorkbenchMouseRegion {
    pub(crate) target: FocusTarget,
    pub(crate) area: MouseRect,
}

/// Use a single shortcut row on short terminals. An operation notice uses the same height.
pub fn workbench_footer_height(height: u16) -> u16 {
    if height < 32 { 1 } else { 3 }
}

/// Shared chrome allocation keeps live mouse input aligned with the renderer.
pub fn workbench_chrome_heights(app: &yoctui_model::App, _width: u16, height: u16) -> [u16; 2] {
    let show_notice = app.operation_display.notice.is_some()
        && !app.operation_display.list_open
        && app.active_dialog().is_none()
        && !app.menu.is_open()
        && !app.onboarding.open
        && !app.command_palette_open
        && !app.keymap_preferences_ui.open
        && !app.notification.as_deref().is_some_and(yoctui_model::notification_requires_acknowledgement);
    let header = if height < 29 && app.platform_menuconfig_visible() { 0 } else { 5 };
    [header, workbench_footer_height(height) * (1 + u16::from(show_notice))]
}

pub const WORKBENCH_SCREENS_LABEL: &str = " All screens ";

pub fn workbench_header_meter_width(width: u16) -> u16 {
    (width / 2).clamp(62, 92).min(width.saturating_sub(2))
}

/// The labels include their padding so rendering and mouse targets agree.
pub fn workbench_tabs(
    app: &yoctui_model::App,
    width: u16,
) -> impl Iterator<Item = (Screen, String)> {
    let active = app
        .tasks
        .values()
        .filter(|task| task.state == yoctui_model::TaskState::Active)
        .count();
    let label = |name, count| {
        if count == 0 {
            format!(" {name} ")
        } else {
            format!(" {name} {count} ")
        }
    };
    [
        (Screen::Dashboard, " Dashboard ".into()),
        (Screen::Tasks, label("Tasks", active)),
        (Screen::Logs, " Logs ".into()),
        (Screen::Errors, label("Errors", app.build.errors)),
        (Screen::BuildHistory, " History ".into()),
        (Screen::Recipes, " Recipes ".into()),
        (Screen::Layers, " Layers ".into()),
        (Screen::Configuration, " Configuration ".into()),
        (Screen::RawMode, " Raw Mode ".into()),
    ]
    .into_iter()
    .scan(
        usize::from(width.saturating_sub(2 + workbench_header_meter_width(width)))
            .saturating_sub(WORKBENCH_SCREENS_LABEL.len()),
        |remaining, (screen, label)| {
            *remaining = remaining.checked_sub(label.len() + 1)?;
            Some((screen, label))
        },
    )
}

pub fn workbench_tabs_visible(app: &yoctui_model::App, width: u16) -> bool {
    width >= 80 && app.zoomed_pane.is_none() && !crate::terminal_owns_input(app)
}

pub(crate) fn workbench_tab_click(
    app: &yoctui_model::App,
    mouse: MouseInput,
    width: u16,
) -> Option<Action> {
    if !workbench_tabs_visible(app, width)
        || mouse.row != 0
        || mouse.kind != MouseKind::Down
        || matches!(
            app.input_owner(),
            FocusTarget::Dialog | FocusTarget::CommandPalette
        )
    {
        return None;
    }
    let right = width - 1 - workbench_header_meter_width(width);
    let menu_start = right - WORKBENCH_SCREENS_LABEL.len() as u16;
    if (menu_start..right).contains(&mouse.column) {
        return Some(Action::OpenNavigateMenu);
    }
    let mut start = 1;
    for (screen, label) in workbench_tabs(app, width) {
        let end = start + label.len() as u16;
        if (start..end).contains(&mouse.column) {
            return Some(if app.screen == screen {
                Action::Focus(FocusTarget::Workspace)
            } else {
                Action::Open(screen)
            });
        }
        start = end + 1;
    }
    None
}

/// Informational screens have no workspace focus to switch to. Keep them
/// beside the navigator even when interactive screens use a pane switcher.
pub fn split_navigator_width(app: &yoctui_model::App, width: u16) -> Option<u16> {
    if width < 100 && yoctui_model::focus_target_is_relevant(app, FocusTarget::Workspace) {
        None
    } else if app.preferences.density == yoctui_model::UiDensity::Compact {
        Some(18)
    } else {
        Some(if app.platform_menuconfig_visible() { width.saturating_sub(80).min(22) } else { 22 })
    }
}

/// Wide pane widths in terminal cells, shared by rendering and hit testing.
pub fn workbench_pane_widths(app: &yoctui_model::App, width: u16, height: u16) -> [u16; 3] {
    let compact = app.preferences.density == yoctui_model::UiDensity::Compact;
    if app.screen == Screen::Tasks {
        let navigator = if compact {
            18
        } else if width == 160 && height == 48 && app.inspector_visible {
            26
        } else {
            22
        };
        let available = width.saturating_sub(navigator);
        let inspector = if app.inspector_visible {
            (width / 4).clamp(32, 46).min(available.saturating_sub(80))
        } else {
            0
        };
        return [navigator, available - inspector, inspector];
    }
    if app.screen == Screen::Workbench {
        let navigator = if compact { 18 } else { 22 };
        return [navigator, width.saturating_sub(navigator), 0];
    }
    let concept = matches!(
        app.screen,
        Screen::Dashboard | Screen::Errors | Screen::Images | Screen::TerminalSessions
    );
    if app.platform_menuconfig_visible()
        || (app.screen == Screen::Hardware && app.hardware.viewer.is_some())
    {
        let navigator = if compact { 18 } else { 22 };
        return [navigator, width.saturating_sub(navigator), 0];
    }
    if !concept
        && width == 160
        && height == 50
        && !matches!(app.screen, Screen::Layers | Screen::Recipes)
    {
        return if app.inspector_visible {
            [28, 86, 46]
        } else {
            [28, 132, 0]
        };
    }
    let navigator = if compact {
        18
    } else if concept && width >= 150 && height >= 50 {
        ((u32::from(width) * 17 / 100) as u16).clamp(22, 30)
    } else if width == 160 && app.screen == Screen::Dashboard {
        26
    } else {
        22
    };
    if !app.inspector_visible
        || matches!(app.screen, Screen::Layers | Screen::Recipes)
        || (app.screen == Screen::TerminalSessions && app.selected_terminal_uses_native_workspace())
    {
        return [navigator, width.saturating_sub(navigator), 0];
    }
    let inspector = if concept && width >= 150 && height >= 50 {
        let percent = if app.screen == Screen::TerminalSessions {
            21
        } else {
            29
        };
        ((u32::from(width) * percent / 100) as u16).max(32)
    } else if width == 160 && app.screen == Screen::Dashboard {
        45
    } else {
        let percent = if app.screen == Screen::Dashboard {
            56
        } else {
            43
        };
        width
            .saturating_sub(navigator)
            .saturating_sub(((u32::from(width) * percent + 50) / 100) as u16)
            .max(28)
    };
    // Keep the central pane usable when the inspector first appears at 130 columns.
    let inspector = if width < 150 {
        inspector.min(width.saturating_sub(navigator + 78).max(30))
    } else {
        inspector
    };
    [
        navigator,
        width.saturating_sub(navigator).saturating_sub(inspector),
        inspector,
    ]
}

/// Terminal Sessions keeps its navigator visible while the active console
/// uses every remaining cell, including the space normally used by Inspector.
pub fn terminal_console_navigator_width(app: &yoctui_model::App, width: u16, height: u16) -> u16 {
    if width >= 130 {
        workbench_pane_widths(app, width, height)[0]
    } else if app.preferences.density == yoctui_model::UiDensity::Compact {
        18
    } else {
        22
    }
}

/// Visible cells available to the selected daemon PTY.
///
/// This mirrors the production shell and Terminal Sessions allocations so a
/// writer can send one exact resize without retaining renderer-owned state.
pub fn terminal_workspace_dimensions(
    app: &yoctui_model::App,
    width: u16,
    height: u16,
) -> Option<yoctui_model::PtyDimensions> {
    let development = app.screen == Screen::Workbench
        && app
            .workbench
            .current()
            .is_some_and(|s| s.focus == yoctui_model::WorkbenchFocus::Terminal);
    if (app.screen != Screen::TerminalSessions
        && !app.platform_menuconfig_visible()
        && !development)
        || app.terminal_browser_visible()
        || app.selected_terminal_session().is_none()
        || app.terminal.mode != yoctui_model::TerminalWorkbenchMode::Live
    {
        return None;
    }
    let shell = workbench_shell(app, width, height)?;
    let (workspace_width, workspace_height) = if app.terminal_console_fullscreen() {
        (
            shell
                .width
                .saturating_sub(terminal_console_navigator_width(app, shell.width, height)),
            shell.height,
        )
    } else if app.zoomed_pane == Some(FocusTarget::Workspace) {
        (shell.width, shell.height.saturating_sub(1))
    } else if app.zoomed_pane.is_some() {
        return None;
    } else if shell.width >= 130 {
        (
            workbench_pane_widths(app, shell.width, height)[1],
            shell.height,
        )
    } else if shell.width >= 100 {
        let navigator = split_navigator_width(app, shell.width)?;
        (shell.width.saturating_sub(navigator), shell.height)
    } else if app.focus == FocusTarget::Workspace {
        (shell.width, shell.height.saturating_sub(1))
    } else {
        return None;
    };
    if app.platform_menuconfig_visible() {
        return Some(yoctui_model::PtyDimensions {
            columns: workspace_width.min(512),
            rows: workspace_height.saturating_sub(1).min(512),
        });
    }
    let terminal_area = MouseRect {
        x: 0,
        y: 0,
        width: workspace_width,
        height: workspace_height.saturating_sub(1),
    };
    if development {
        let height = workspace_height.saturating_sub(u16::from(app.offline_notice().is_some()) * 2);
        let layout = crate::development_workbench_layout(
            0,
            0,
            workspace_width,
            height,
            app.workbench.current().is_some_and(|s| s.panel_zoom),
        );
        let columns = layout.output[2].saturating_sub(2).min(512);
        let rows = layout.output[3].saturating_sub(4).min(512);
        return (columns >= 2 && rows > 0).then_some(yoctui_model::PtyDimensions { columns, rows });
    }
    let mut panes = Vec::new();
    if app.terminal.single_session {
        panes.push((terminal_area, app.pane_layout.focused));
    } else {
        collect_terminal_mouse_panes(&app.pane_layout.root, terminal_area, &mut panes);
    }
    let pane = panes
        .iter()
        .find(|(_, id)| *id == app.pane_layout.focused)?;
    // Mirrors the renderer's single metadata row. History and search must not
    // change the terminal size underneath a running shell or full-screen tool.
    let status_rows = 1;
    let columns = pane.0.width.saturating_sub(2);
    let rows = pane.0.height.saturating_sub(2 + status_rows);
    if columns < 2 || rows == 0 {
        return None;
    }
    let columns = columns.min(512);
    let rows = rows.min(512);
    Some(yoctui_model::PtyDimensions { columns, rows })
}

pub(crate) fn workbench_shell(
    app: &yoctui_model::App,
    width: u16,
    height: u16,
) -> Option<MouseRect> {
    let [header, footer] = workbench_chrome_heights(app, width, height);
    (width >= 80 && height >= 24).then_some(MouseRect {
        x: 0,
        y: header,
        width,
        height: height.saturating_sub(header + footer),
    })
}

pub(crate) fn workbench_mouse_region(
    mouse: MouseInput,
    app: &yoctui_model::App,
    shell: MouseRect,
    total_height: u16,
) -> Option<WorkbenchMouseRegion> {
    if !shell.contains(mouse) {
        return None;
    }
    if app.terminal_console_fullscreen() {
        let navigator_width = terminal_console_navigator_width(app, shell.width, total_height);
        let navigator = MouseRect {
            width: navigator_width,
            ..shell
        };
        if navigator.contains(mouse) {
            return Some(WorkbenchMouseRegion {
                target: FocusTarget::Navigator,
                area: navigator,
            });
        }
        return Some(WorkbenchMouseRegion {
            target: FocusTarget::Workspace,
            area: MouseRect {
                x: navigator.right(),
                width: shell.right().saturating_sub(navigator.right()),
                ..shell
            },
        });
    }
    if let Some(target) = app.zoomed_pane {
        let area = MouseRect {
            y: shell.y + 1,
            height: shell.height.saturating_sub(1),
            ..shell
        };
        return area
            .contains(mouse)
            .then_some(WorkbenchMouseRegion { target, area });
    }
    if shell.width >= 130 {
        let [navigator_width, workspace_width, _] =
            workbench_pane_widths(app, shell.width, total_height);
        let navigator = MouseRect {
            width: navigator_width,
            ..shell
        };
        let workspace = MouseRect {
            x: shell.x + navigator_width,
            width: workspace_width,
            ..shell
        };
        let inspector = MouseRect {
            x: workspace.right(),
            width: shell.right().saturating_sub(workspace.right()),
            ..shell
        };
        return [
            WorkbenchMouseRegion {
                target: FocusTarget::Navigator,
                area: navigator,
            },
            WorkbenchMouseRegion {
                target: FocusTarget::Workspace,
                area: workspace,
            },
            WorkbenchMouseRegion {
                target: FocusTarget::Inspector,
                area: inspector,
            },
        ]
        .into_iter()
        .find(|region| region.area.contains(mouse));
    }
    if let Some(width) = split_navigator_width(app, shell.width) {
        let navigator = MouseRect {
            width,
            ..shell
        };
        if navigator.contains(mouse) {
            return Some(WorkbenchMouseRegion {
                target: FocusTarget::Navigator,
                area: navigator,
            });
        }
        return Some(WorkbenchMouseRegion {
            target: if app.focus == FocusTarget::Inspector {
                FocusTarget::Inspector
            } else {
                FocusTarget::Workspace
            },
            area: MouseRect {
                x: navigator.right(),
                width: shell.right().saturating_sub(navigator.right()),
                ..shell
            },
        });
    }
    if mouse.row == shell.y {
        return narrow_switcher_target(app, mouse.column).map(|target| WorkbenchMouseRegion {
            target,
            area: shell,
        });
    }
    Some(WorkbenchMouseRegion {
        target: match app.focus {
            FocusTarget::Navigator => FocusTarget::Navigator,
            FocusTarget::Inspector => FocusTarget::Inspector,
            FocusTarget::Workspace | FocusTarget::Dialog | FocusTarget::CommandPalette => {
                FocusTarget::Workspace
            }
        },
        area: MouseRect {
            y: shell.y + 1,
            height: shell.height.saturating_sub(1),
            ..shell
        },
    })
}

pub(crate) fn narrow_switcher_target(app: &yoctui_model::App, column: u16) -> Option<FocusTarget> {
    let mut cursor = "Panes: ".len() as u16;
    for target in yoctui_model::pane_focus_targets(app) {
        let name = target.label();
        let width = name.len() as u16 + u16::from(app.focus == target) * 2;
        if (cursor..cursor.saturating_add(width)).contains(&column) {
            return Some(target);
        }
        cursor = cursor.saturating_add(width + 2);
    }
    None
}
