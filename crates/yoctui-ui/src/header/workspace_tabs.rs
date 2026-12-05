fn header_workspace_name(app: &App) -> &'static str {
    match app.screen {
        Screen::Insights => "Insights",
        Screen::LayerRelationships => "Layer relationships",
        Screen::Bbmask => "BBMASK",
        screen => yoctui_model::workspace_screen_destination(screen).label(),
    }
}

fn render_workspace_tabs(frame: &mut Frame, app: &App, area: Rect, palette: &ThemePalette) {
    let current = header_workspace_name(app);
    let active = if palette.attribute_only {
        palette.selected().add_modifier(Modifier::BOLD)
    } else {
        palette
            .base()
            .fg(palette.background)
            .bg(palette.focused_border)
            .add_modifier(Modifier::BOLD)
    };
    frame.render_widget(
        Paragraph::new(" ".repeat(usize::from(area.width))).style(palette.navigation_surface()),
        area,
    );
    let width = area.width.saturating_add(2);
    let meter_width = yoctui_app::workbench_header_meter_width(width);
    let header =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(meter_width)]).split(area);
    render_resource_meters(frame, app, header[1]);
    let area = header[0];
    if !yoctui_app::workbench_tabs_visible(app, width) {
        frame.render_widget(
            Line::from(Span::styled(
                bounded_cell_text(&format!(" {current} "), area.width),
                active,
            )),
            area,
        );
        return;
    }
    let menu_label = yoctui_app::WORKBENCH_SCREENS_LABEL;
    let columns = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(menu_label.len() as u16),
    ])
    .split(area);
    let mut selected_tab = false;
    let mut tabs = Vec::new();
    for (screen, label) in yoctui_app::workbench_tabs(app, width) {
        let selected = app.screen == screen;
        selected_tab |= selected;
        if !tabs.is_empty() {
            tabs.push(Span::raw(" "));
        }
        let style = if selected {
            active
        } else {
            palette.title_strip().fg(palette.secondary_foreground)
        };
        tabs.push(Span::styled(label, style));
    }
    let current = if selected_tab {
        Line::default()
    } else {
        let width = columns[0]
            .width
            .saturating_sub(tabs.iter().map(Span::width).sum::<usize>() as u16 + 2);
        let label = format!(" {current} ");
        if Line::raw(&label).width() <= usize::from(width) {
            Line::from(Span::styled(label, active))
        } else {
            Line::default()
        }
    };
    render_header_columns(frame, columns[0], tabs, current);
    frame.render_widget(
        Line::styled(
            menu_label,
            palette.title_strip().add_modifier(Modifier::BOLD),
        ),
        columns[1],
    );
}
