fn render_workspace_tabs(frame: &mut Frame, app: &App, area: Rect, palette: &ThemePalette) {
    let current = match app.screen {
        Screen::Insights => "Insights",
        Screen::LayerRelationships => "Layer relationships",
        Screen::Bbmask => "BBMASK",
        screen => yoctui_model::workspace_screen_destination(screen).label(),
    };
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
    if !yoctui_app::workbench_tabs_visible(app, area.width.saturating_add(2)) {
        frame.render_widget(Line::styled(format!(" {current} "), active), area);
        return;
    }
    let mut selected_tab = false;
    let mut tabs = Vec::new();
    for (screen, label) in yoctui_app::workbench_tabs(app) {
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
        let width = area
            .width
            .saturating_sub(tabs.iter().map(Span::width).sum::<usize>() as u16 + 2);
        Line::styled(bounded_cell_text(&format!(" {current} "), width), active)
    };
    render_header_columns(frame, area, tabs, current);
}
