pub(crate) fn shortcut_rail<'a>(app: &App, shortcuts: &'a str) -> Line<'a> {
    let palette = ThemePalette::for_app(app);
    let key_color = if app.theme == Theme::DarkPro {
        palette.warning
    } else {
        palette.informational
    };
    let mut spans = Vec::new();
    for (index, item) in shortcuts.split(" | ").enumerate() {
        if index > 0 {
            spans.push(Span::styled(
                "   ",
                palette.role(palette.disabled, Modifier::DIM),
            ));
        }
        for (part_index, part) in item.split(" · ").enumerate() {
            if part_index > 0 {
                spans.push(Span::styled(
                    " · ",
                    palette.role(palette.muted, Modifier::DIM),
                ));
            }
            if let Some((key, action)) = part.split_once(' ')
                && (key.len() == 1
                    || key.starts_with(['<', '['])
                    || key
                        .strip_prefix('F')
                        .is_some_and(|number| number.parse::<u8>().is_ok())
                    || key.contains(['+', '/', '→'])
                    || matches!(key, "Enter" | "Esc" | "Tab" | "Space" | "Backspace"))
            {
                let tone = match key {
                    "Enter" | "Space" => palette.success,
                    "Esc" | "q" => palette.warning,
                    "F1" | "F12" => palette.accent,
                    _ => key_color,
                };
                // The keycap occupies just the original key cells. Keep
                // descriptions and compact terminal layout unchanged.
                spans.push(Span::styled(key, palette.keycap(tone)));
                spans.push(Span::raw(format!(" {action}")));
            } else {
                spans.push(Span::styled(
                    part,
                    palette.role(palette.muted, Modifier::DIM),
                ));
            }
        }
    }
    Line::from(spans)
}

pub(crate) fn workbench_footer(frame: &mut Frame, app: &App, area: Rect, _now: SystemTime) {
    let palette = ThemePalette::for_app(app);
    let block = Block::default()
        .borders(if area.height >= 3 {
            Borders::ALL
        } else if area.height == 1 {
            Borders::NONE
        } else if area.width == LITERAL_REFERENCE_WIDTH && app.screen == Screen::Tasks {
            Borders::LEFT | Borders::RIGHT | Borders::BOTTOM
        } else {
            Borders::BOTTOM
        })
        .border_type(crate::terminal_workspace::workbench_border_type(app))
        .style(palette.surface())
        .border_style(Style::default().fg(palette.inactive_border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let shortcuts = if app.preferences.footer_shortcuts {
        footer_rail_shortcuts(app, inner.width)
    } else {
        "F1 Help | shortcuts hidden".into()
    };
    let rail = shortcut_rail(app, &shortcuts);
    if crate::retro::enabled(app) && usize::from(inner.width) >= shortcuts.len() + 14 {
        crate::retro::stripes(frame, inner.right() - 11, inner.y, palette);
    }
    frame.render_widget(Paragraph::new(rail), inner);
}
