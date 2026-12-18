//! Navigator render.
use super::*;

pub(crate) fn navigator(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    task_rows: Option<&[TaskRowRef<'_>]>,
) {
    if area.width == 26 && app.screen == Screen::Tasks {
        literal_project_navigator(frame, app, area, task_rows.unwrap_or_default());
        return;
    }
    const DESTINATIONS: [(&str, Screen, WorkspaceDestination); 32] = [
        (
            "Dashboard",
            Screen::Dashboard,
            WorkspaceDestination::Dashboard,
        ),
        ("Tasks", Screen::Tasks, WorkspaceDestination::Tasks),
        (
            "Insights",
            Screen::Insights,
            WorkspaceDestination::Dashboard,
        ),
        ("Layers", Screen::Layers, WorkspaceDestination::Layers),
        ("Recipes", Screen::Recipes, WorkspaceDestination::Recipes),
        ("Packages", Screen::Packages, WorkspaceDestination::Packages),
        ("Images", Screen::Images, WorkspaceDestination::Images),
        ("Hardware", Screen::Hardware, WorkspaceDestination::Hardware),
        ("Kernel", Screen::Kernel, WorkspaceDestination::Kernel),
        (
            "U-Boot / BIOS",
            Screen::Firmware,
            WorkspaceDestination::Firmware,
        ),
        ("SDK", Screen::Sdk, WorkspaceDestination::Sdk),
        (
            "Workbench",
            Screen::Workbench,
            WorkspaceDestination::Workbench,
        ),
        (
            "Performance",
            Screen::BuildPerformance,
            WorkspaceDestination::BuildPerformance,
        ),
        ("Logs", Screen::Logs, WorkspaceDestination::Logs),
        ("Errors", Screen::Errors, WorkspaceDestination::Errors),
        (
            "Configuration",
            Screen::Configuration,
            WorkspaceDestination::Configuration,
        ),
        (
            "Dependencies",
            Screen::Dependencies,
            WorkspaceDestination::Dependencies,
        ),
        (
            "Build directory",
            Screen::Layers,
            WorkspaceDestination::BuildDirectory,
        ),
        ("Testing", Screen::Testing, WorkspaceDestination::Testing),
        ("Security", Screen::Security, WorkspaceDestination::Security),
        ("QA", Screen::Qa, WorkspaceDestination::Qa),
        ("Raw Mode", Screen::RawMode, WorkspaceDestination::RawMode),
        (
            "Terminal Sessions",
            Screen::TerminalSessions,
            WorkspaceDestination::TerminalSessions,
        ),
        ("Devtool", Screen::Devtool, WorkspaceDestination::Devtool),
        ("QEMU / Wic", Screen::Images, WorkspaceDestination::QemuWic),
        (
            "Maintenance",
            Screen::Maintenance,
            WorkspaceDestination::Maintenance,
        ),
        (
            "Build environment",
            Screen::BuildEnvironment,
            WorkspaceDestination::BuildEnvironment,
        ),
        (
            "Compatibility",
            Screen::Compatibility,
            WorkspaceDestination::Compatibility,
        ),
        ("Daemons", Screen::Daemons, WorkspaceDestination::Daemons),
        (
            "Diff tool",
            Screen::DiffTool,
            WorkspaceDestination::DiffTool,
        ),
        (
            "GitUI",
            Screen::TerminalSessions,
            WorkspaceDestination::GitUi,
        ),
        ("Settings", Screen::Settings, WorkspaceDestination::Settings),
    ];
    enum NavigatorRow<'a> {
        Group {
            name: &'a str,
            index: usize,
        },
        Destination {
            name: &'a str,
            screen: Screen,
            destination: WorkspaceDestination,
            index: usize,
        },
    }

    let mut rows = Vec::new();
    for (group_index, group) in NAVIGATOR_GROUPS.iter().enumerate() {
        rows.push(NavigatorRow::Group {
            name: group.label,
            index: group_index,
        });
        if app.navigator_groups_expanded[group_index] {
            rows.extend(DESTINATIONS[group.start..group.end].iter().enumerate().map(
                |(offset, (name, screen, destination))| NavigatorRow::Destination {
                    name,
                    screen: *screen,
                    destination: *destination,
                    index: group.start + offset,
                },
            ));
        }
    }

    let expected_visible = usize::from(area.height.saturating_sub(2));
    let total = app.navigator_visible_row_count();
    let start = app.navigator_viewport_start(expected_visible);
    let indicator = BoundedScrollIndicator::new(start, expected_visible, total);
    let heading = if area.width < 22 { "Nav" } else { "Navigator" };
    let title = indicator
        .title_label(
            Some(app.navigator_visual_row()),
            false,
            app.preferences.symbols == SymbolPreference::Unicode,
        )
        .map_or_else(|| heading.into(), |cue| format!("{heading} · {cue}"));
    let palette = ThemePalette::for_app(app);
    let block = pane_block(app, &title, app.focus == FocusTarget::Navigator)
        .style(palette.navigation_surface());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let visible = usize::from(inner.height);
    let start = app.navigator_viewport_start(visible);
    let active_destination = yoctui_model::workspace_screen_destination(app.screen);
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let width = usize::from(inner.width);
    let lines = rows
        .iter()
        .skip(start)
        .take(visible)
        .map(|row| match row {
            NavigatorRow::Group { name, index } => {
                let expanded = app.navigator_groups_expanded[*index];
                let selected = !expanded && app.navigator_group_index() == *index;
                Line::from(Span::styled(
                    format!(
                        "{} {name:<width$}",
                        match (expanded, unicode) {
                            (true, true) => "▾",
                            (false, true) => "▸",
                            (true, false) => "-",
                            (false, false) => "+",
                        },
                        width = width.saturating_sub(2)
                    ),
                    if selected {
                        selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator))
                    } else {
                        palette
                            .title_strip()
                            .fg(palette.secondary_foreground)
                            .add_modifier(Modifier::BOLD)
                    },
                ))
            }
            NavigatorRow::Destination {
                name,
                screen,
                destination,
                index,
            } => {
                let selected = *index == app.navigator_selection;
                let active = *screen == app.screen && *destination == active_destination;
                let availability = compatibility_ui_workspace_destination_action_availability(
                    &app.workspace_compatibility,
                    *destination,
                );
                let marker = match availability.state {
                    WorkspaceAvailabilityState::Available if unicode => "▱",
                    WorkspaceAvailabilityState::Available => "+",
                    WorkspaceAvailabilityState::AvailableWithLimitations => "~",
                    WorkspaceAvailabilityState::Unavailable if unicode => "×",
                    WorkspaceAvailabilityState::Unavailable => "x",
                    WorkspaceAvailabilityState::Unknown => " ",
                    WorkspaceAvailabilityState::Unsupported => "!",
                };
                let badge = navigator_badge(app, *destination);
                let content_width = width.saturating_sub(4);
                let badge_width = badge.chars().count();
                let label_width = content_width.saturating_sub(badge_width);
                let name = if name.len() > label_width {
                    match *destination {
                        WorkspaceDestination::BuildDirectory => "Build dir",
                        WorkspaceDestination::BuildEnvironment => "Build env",
                        WorkspaceDestination::TerminalSessions => "Terminals",
                        WorkspaceDestination::Configuration => "Config",
                        WorkspaceDestination::Compatibility => "Compat.",
                        WorkspaceDestination::Firmware => "U-Boot/BIOS",
                        _ => *name,
                    }
                } else {
                    *name
                };
                let label = name.chars().take(label_width).collect::<String>();
                Line::from(vec![
                    Span::styled(
                        if active && unicode {
                            "▌ "
                        } else if active {
                            "> "
                        } else {
                            "  "
                        },
                        palette.focus().add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(format!("{marker} {label:<label_width$}{badge}")),
                ])
                .style(
                    if selected && pane_has_focus(app, FocusTarget::Navigator) {
                        selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator))
                    } else if active {
                        palette.title_strip().add_modifier(Modifier::BOLD)
                    } else if selected {
                        selection_style(app, true, false)
                    } else {
                        compatibility_workspace_state_style(app, availability.state)
                    },
                )
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(Text::from(lines)), inner);
}

pub(crate) fn navigator_badge(app: &App, destination: WorkspaceDestination) -> String {
    match destination {
        WorkspaceDestination::Tasks => {
            let active = app
                .tasks
                .values()
                .filter(|task| task.state == TaskState::Active)
                .count();
            if active > 0 {
                format!(" {active}")
            } else {
                String::new()
            }
        }
        WorkspaceDestination::Errors => {
            if app.build.errors > 0 {
                format!(" {}", app.build.errors)
            } else {
                String::new()
            }
        }
        WorkspaceDestination::Logs if app.logs.paused_len.is_some() => " PAUSE".into(),
        WorkspaceDestination::Logs if app.logs.follow && !app.is_offline() => " LIVE".into(),
        WorkspaceDestination::Devtool => {
            if app.devtool_statuses.is_empty() {
                String::new()
            } else {
                format!(" {}", app.devtool_statuses.len())
            }
        }
        _ => String::new(),
    }
}

pub(crate) fn project_tree_child(
    app: &App,
    label: &str,
    marker: &str,
    width: usize,
    selected: bool,
    palette: ThemePalette,
) -> Line<'static> {
    let content_width = width.saturating_sub(4);
    let label = label.chars().take(content_width).collect::<String>();
    let row = format!("  {marker} {label:<content_width$}");
    if selected {
        Line::styled(
            row,
            selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator)),
        )
    } else {
        Line::from(vec![
            Span::styled(
                format!("  {marker} "),
                palette.role(palette.warning, Modifier::BOLD),
            ),
            Span::raw(format!("{label:<content_width$}")),
        ])
    }
}

pub(crate) fn project_tree_group(
    label: &str,
    width: usize,
    palette: ThemePalette,
) -> Line<'static> {
    Line::styled(
        format!("▾ {label:<width$}", width = width.saturating_sub(2)),
        palette.role(palette.warning, Modifier::BOLD),
    )
}

pub(crate) fn literal_project_navigator(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    task_rows: &[TaskRowRef<'_>],
) {
    let palette = ThemePalette::for_app(app);
    let block = pane_block(app, "Navigator", app.focus == FocusTarget::Navigator)
        .style(palette.navigation_surface());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let sections = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    let width = usize::from(sections[0].width);
    let selected_screen = app.navigator_screen();
    let mut lines = Vec::new();

    lines.push(project_tree_group("Layers", width, palette));
    if app.workspace.layers.is_empty() {
        lines.push(project_tree_child(
            app,
            "discovering…",
            "▱",
            width,
            selected_screen == Screen::Layers,
            palette,
        ));
    } else {
        for (index, layer) in app.workspace.layers.iter().take(7).enumerate() {
            lines.push(project_tree_child(
                app,
                &layer.name,
                "▱",
                width,
                selected_screen == Screen::Layers && index == app.layer_selection,
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Recipes", width, palette));
    if app.workspace.recipes.is_empty() {
        lines.push(project_tree_child(
            app,
            "discovering…",
            "▸",
            width,
            selected_screen == Screen::Recipes,
            palette,
        ));
    } else {
        for (index, recipe) in app.workspace.recipes.iter().take(3).enumerate() {
            lines.push(project_tree_child(
                app,
                &recipe.name,
                "▸",
                width,
                selected_screen == Screen::Recipes && index == app.recipe_selection,
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Images", width, palette));
    if app.available_images.is_empty() {
        lines.push(project_tree_child(
            app,
            "none discovered",
            "▱",
            width,
            selected_screen == Screen::Images,
            palette,
        ));
    } else {
        for image in app.available_images.iter().take(2) {
            lines.push(project_tree_child(
                app,
                image,
                "▱",
                width,
                selected_screen == Screen::Images
                    && app.build.target.as_deref() == Some(image.as_str()),
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Tasks", width, palette));
    for (label, screen) in [
        ("Build", Screen::Tasks),
        ("Workbench", Screen::Workbench),
        ("Performance", Screen::BuildPerformance),
        ("Test", Screen::Testing),
        ("QA", Screen::Qa),
        ("Devtool", Screen::Devtool),
        ("Wic", Screen::Images),
        ("SDK", Screen::Sdk),
        ("Security", Screen::Security),
        ("Utility", Screen::Maintenance),
    ] {
        lines.push(project_tree_child(
            app,
            label,
            "▱",
            width,
            selected_screen == screen,
            palette,
        ));
    }

    lines.push(project_tree_group("Tools", width, palette));
    lines.push(project_tree_child(
        app,
        "Diff tool",
        "▱",
        width,
        app.navigator_compatibility_destination() == WorkspaceDestination::DiffTool,
        palette,
    ));
    lines.push(project_tree_child(
        app,
        "GitUI",
        "▱",
        width,
        app.navigator_compatibility_destination() == WorkspaceDestination::GitUi,
        palette,
    ));
    lines.push(project_tree_group("Targets", width, palette));
    let machine = app
        .workspace
        .variables
        .get("MACHINE")
        .map_or("unknown", String::as_str);
    lines.push(project_tree_child(app, machine, "▱", width, false, palette));
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        sections[0],
    );

    let layer = app
        .workspace
        .layers
        .get(app.layer_selection)
        .map_or("--", |layer| layer.name.as_str());
    let job = app
        .daemon
        .jobs
        .last()
        .map_or_else(|| "--".into(), |job| job.id.to_string());
    let pid = task_rows
        .get(app.task_progress_scroll)
        .and_then(|row| match row {
            TaskRowRef::Task { task, .. } => task.pid,
            TaskRowRef::WaitingSummary(_) => None,
        });
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("L:", palette.role(palette.warning, Modifier::BOLD)),
            Span::raw(format!(" {layer}  ")),
            Span::styled("R:", palette.role(palette.success, Modifier::BOLD)),
            Span::raw(format!(" {job}  ")),
            Span::styled("P:", palette.role(palette.informational, Modifier::BOLD)),
            Span::raw(pid.map_or_else(|| "--".into(), |pid| pid.to_string())),
        ])),
        sections[1],
    );
}
