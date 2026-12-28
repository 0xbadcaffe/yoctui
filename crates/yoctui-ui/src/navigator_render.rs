//! Navigator render.
use super::*;
mod accents;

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
            group: usize,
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
                    group: group_index,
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
                let tail = if crate::retro::enabled(app) && width >= name.len() + 7 {
                    " ///"
                } else {
                    ""
                };
                Line::from(Span::styled(
                    format!(
                        "{} {name:<width$}{tail}",
                        match (expanded, unicode) {
                            (true, true) => "▾",
                            (false, true) => "▸",
                            (true, false) => "-",
                            (false, false) => "+",
                        },
                        width = width.saturating_sub(2 + tail.len())
                    ),
                    if selected {
                        selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator))
                    } else {
                        palette
                            .title_strip()
                            .fg(accents::tone(palette, *index))
                            .add_modifier(Modifier::BOLD)
                    },
                ))
            }
            NavigatorRow::Destination {
                name,
                screen,
                destination,
                index,
                group,
            } => {
                let selected = *index == app.navigator_selection;
                let active = *screen == app.screen && *destination == active_destination;
                let availability = compatibility_ui_workspace_destination_action_availability(
                    &app.workspace_compatibility,
                    *destination,
                );
                let marker = match availability.state {
                    WorkspaceAvailabilityState::Available if unicode => {
                        accents::glyph(*destination, *screen)
                    }
                    WorkspaceAvailabilityState::Available => "+",
                    WorkspaceAvailabilityState::AvailableWithLimitations => "~",
                    WorkspaceAvailabilityState::Unavailable if unicode => "×",
                    WorkspaceAvailabilityState::Unavailable => "x",
                    WorkspaceAvailabilityState::Unknown => " ",
                    WorkspaceAvailabilityState::Unsupported => "!",
                };
                let badge = navigator_badge(app, *destination);
                let badge_tone = match destination {
                    WorkspaceDestination::Errors => palette.error,
                    WorkspaceDestination::Logs if app.logs.paused_len.is_some() => palette.warning,
                    _ => palette.success,
                };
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
                    if availability.state == WorkspaceAvailabilityState::Available && !selected {
                        Span::styled(marker, Style::default().fg(accents::tone(palette, *group)))
                    } else {
                        Span::raw(marker)
                    },
                    Span::raw(format!(" {label:<label_width$}")),
                    Span::styled(
                        badge,
                        Style::default().fg(badge_tone).add_modifier(Modifier::BOLD),
                    ),
                ])
                .style(
                    if selected && pane_has_focus(app, FocusTarget::Navigator) {
                        selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator))
                    } else if active {
                        palette.title_strip().add_modifier(Modifier::BOLD)
                    } else if selected {
                        selection_style(app, true, false)
                    } else if availability.state == WorkspaceAvailabilityState::Available
                        && !palette.attribute_only
                    {
                        palette.navigation_surface()
                    } else {
                        compatibility_workspace_state_style(app, availability.state)
                    },
                )
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(Text::from(lines)), inner);
}

include!("navigator_render/details.rs");
