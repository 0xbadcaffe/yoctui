pub(crate) fn collect_terminal_panes(
    node: &PaneNode,
    area: Rect,
    output: &mut Vec<(Rect, yoctui_model::PaneId)>,
) {
    match node {
        PaneNode::Leaf { id } => output.push((area, *id)),
        PaneNode::Split {
            axis,
            ratio_per_mille,
            first,
            second,
        } => {
            let ratio = f32::from(*ratio_per_mille) / 1000.0;
            let (first_area, second_area) = match axis {
                SplitAxis::Horizontal => {
                    let first_width = (f32::from(area.width) * ratio) as u16;
                    let first_width = first_width.max(1).min(area.width.saturating_sub(1));
                    (
                        Rect {
                            width: first_width,
                            ..area
                        },
                        Rect {
                            x: area.x + first_width,
                            width: area.width - first_width,
                            ..area
                        },
                    )
                }
                SplitAxis::Vertical => {
                    let first_height = (f32::from(area.height) * ratio) as u16;
                    let first_height = first_height.max(1).min(area.height.saturating_sub(1));
                    (
                        Rect {
                            height: first_height,
                            ..area
                        },
                        Rect {
                            y: area.y + first_height,
                            height: area.height - first_height,
                            ..area
                        },
                    )
                }
            };
            collect_terminal_panes(first, first_area, output);
            collect_terminal_panes(second, second_area, output);
        }
    }
}

pub(crate) fn pane_switcher(frame: &mut Frame, app: &App, area: Rect) {
    let palette = ThemePalette::for_app(app);
    let mut tabs = vec![Span::styled("Panes: ", palette.surface().fg(palette.muted))];
    for target in yoctui_model::pane_focus_targets(app) {
        if app.focus == target {
            tabs.push(Span::styled(
                format!("[{}]", target.label()),
                palette.selected().add_modifier(Modifier::BOLD),
            ));
        } else {
            tabs.push(Span::raw(target.label()));
        }
        tabs.push(Span::raw("  "));
    }
    tabs.push(Span::styled(
        "Tab/Shift+Tab",
        palette.surface().fg(palette.muted),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(tabs)).style(palette.surface()),
        area,
    );
}

pub(crate) fn pane_block(app: &App, title: &str, focused: bool) -> Block<'static> {
    pane_frame(app, focused).title(format!(" {title} "))
}

/// Install workbench chrome without constraining the caller's titles or border sides.
pub(crate) fn pane_frame(app: &App, focused: bool) -> Block<'static> {
    let palette = ThemePalette::for_app(app);
    let focused = focused && !background_input_suspended(app);
    let title_style = if focused {
        palette.selected().add_modifier(Modifier::BOLD)
    } else if app.theme == Theme::MidnightViolet {
        palette
            .title_strip()
            .fg(palette.accent)
            .add_modifier(Modifier::BOLD)
    } else if app.theme == Theme::DarkPro {
        palette
            .surface()
            .fg(palette.informational)
            .add_modifier(Modifier::BOLD)
    } else {
        palette.title_strip().add_modifier(Modifier::BOLD)
    };
    Block::bordered()
        .style(palette.surface())
        .title_style(title_style)
        .border_type(workbench_border_type(app))
        .border_style(if focused {
            palette.focus()
        } else {
            Style::default().fg(palette.inactive_border)
        })
}

pub(crate) fn workbench_border_type(app: &App) -> BorderType {
    if app.preferences.symbols == SymbolPreference::Unicode {
        BorderType::Rounded
    } else {
        BorderType::Plain
    }
}

pub(crate) fn pane_styles(app: &App) -> PaneStyles {
    let palette = ThemePalette::for_app(app);
    PaneStyles {
        base: palette.surface(),
        border: Style::default().fg(palette.inactive_border),
        focused_border: palette.focus(),
        selected: palette.selected(),
        inactive_selected: if palette.attribute_only {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
                .fg(palette.secondary_foreground)
                .add_modifier(Modifier::UNDERLINED)
        },
        table_header: palette.role(palette.table_header, Modifier::BOLD),
        muted: palette.role(palette.muted, Modifier::DIM),
    }
}
