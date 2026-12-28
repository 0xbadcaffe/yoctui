//! Menu render.
use super::*;

fn application_menu_palette(app: &App) -> ThemePalette {
    ThemePalette::for_theme(
        app.preferences.menu_theme.unwrap_or(app.theme),
        app.color_enabled,
    )
}

pub(crate) fn menu_overlay(frame: &mut Frame, app: &App, area: Rect) {
    let items = app.active_menu_items();
    if app.menu.kind == Some(yoctui_model::MenuKind::Application)
        && yoctui_app::application_menu_bounds(app, area.width, area.height, items.len()).is_some()
    {
        application_menu_overlay(frame, app, area, &items);
        return;
    }
    let width = area.width.saturating_sub(4).min(94);
    let height = area
        .height
        .saturating_sub(2)
        .min(
            u16::try_from(items.len())
                .unwrap_or(u16::MAX)
                .saturating_add(10),
        )
        .min(28);
    if width < 36 || height < 10 {
        return;
    }
    let popup = Rect::new(
        (area.width.saturating_sub(width)) / 2,
        (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    let (outer, palette) = match app.menu.kind {
        Some(yoctui_model::MenuKind::Application) => {
            let palette = application_menu_palette(app);
            frame.render_widget(Clear, popup);
            let outer = DialogShell::new(
                "Yoctui Application Menu",
                DialogTone::Standard,
                crate::dialogs::dialog_styles_for_theme(palette),
            )
            .block()
            .border_type(crate::terminal_workspace::workbench_border_type(app));
            (outer, palette)
        }
        Some(yoctui_model::MenuKind::Context(destination)) => {
            clear_popup(frame, app, popup);
            (
                dialog_block(
                    app,
                    format!("{} actions", destination.label()),
                    DialogTone::Standard,
                ),
                ThemePalette::for_app(app),
            )
        }
        None => return,
    };
    let inner = outer.inner(popup);
    frame.render_widget(outer, popup);
    if inner.is_empty() {
        return;
    }
    let regions = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(4),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .split(inner);
    let groups = yoctui_model::ApplicationMenuGroup::ALL
        .iter()
        .enumerate()
        .map(|(index, group)| {
            if app.menu.kind == Some(yoctui_model::MenuKind::Application)
                && index == app.menu.group_selection
            {
                format!("[{}]", group.label())
            } else {
                group.label().to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("  ");
    let prefix = if app.menu.typed_prefix.is_empty() {
        "type-ahead: <empty>".into()
    } else {
        format!("type-ahead: {}_", app.menu.typed_prefix)
    };
    frame.render_widget(
        Paragraph::new(vec![Line::raw(groups), Line::raw(prefix)]).style(palette.base()),
        regions[0],
    );

    let selected = app.menu.item_selection.min(items.len().saturating_sub(1));
    let visible = usize::from(regions[1].height.saturating_sub(3)).max(1);
    let start = selected
        .saturating_sub(visible / 2)
        .min(items.len().saturating_sub(visible));
    let catalog_title = BoundedScrollIndicator::new(start, visible, items.len())
        .title_label(
            (!items.is_empty()).then_some(selected),
            true,
            app.preferences.symbols == SymbolPreference::Unicode,
        )
        .map_or_else(
            || "Catalog actions".into(),
            |cue| format!("Catalog actions · {cue}"),
        );
    let rows = items
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .map(|(index, item)| {
            let availability = item.disabled_reason.as_deref().unwrap_or("available");
            let safety = match item.safety {
                yoctui_model::OperatorActionSafety::ReadOnly => "read-only",
                yoctui_model::OperatorActionSafety::ConfirmationRequired => "confirm",
                yoctui_model::OperatorActionSafety::DestructiveConfirmation => "DESTRUCTIVE",
            };
            Row::new([
                format!(
                    "{} {}",
                    if index == selected { ">" } else { " " },
                    item.label
                ),
                item.shortcut.to_owned(),
                safety.to_owned(),
                availability.to_owned(),
            ])
            .style(if index == selected {
                dialog_selected_style(app, true)
            } else if item.enabled() {
                palette.base()
            } else {
                palette.role(palette.disabled, Modifier::DIM)
            })
        });
    frame.render_widget(
        Table::new(
            rows,
            [
                Constraint::Percentage(34),
                Constraint::Length(14),
                Constraint::Length(12),
                Constraint::Percentage(45),
            ],
        )
        .header(
            Row::new(["Action", "Shortcut", "Safety", "Availability"])
                .style(palette.role(palette.heading, Modifier::BOLD)),
        )
        .block(Block::default().title(catalog_title).borders(Borders::ALL)),
        regions[1],
    );

    let detail = items.get(selected).map_or_else(
        || "No contextual catalog actions are available for this workspace.".into(),
        |item| {
            format!(
                "{}\n{} · {}",
                item.description,
                item.action_id.as_str(),
                item.disabled_reason
                    .as_deref()
                    .unwrap_or("available through the existing typed route")
            )
        },
    );
    frame.render_widget(
        Paragraph::new(detail)
            .block(
                Block::default()
                    .title("Selected action")
                    .borders(Borders::ALL),
            )
            .wrap(Wrap { trim: true }),
        regions[2],
    );
    frame.render_widget(
        Paragraph::new(bounded_cell_text(
            "Esc/F12 close · Enter activate · ↑/↓ items · ←/→ groups · type prefix · Backspace",
            regions[3].width,
        ))
        .style(palette.role(palette.secondary_foreground, Modifier::DIM)),
        regions[3],
    );
}

pub(crate) fn application_menu_overlay(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    items: &[yoctui_model::MenuItem],
) {
    let palette = application_menu_palette(app);
    let Some((left, top, width, height)) =
        yoctui_app::application_menu_bounds(app, area.width, area.height, items.len())
    else {
        return;
    };
    let popup = Rect::new(area.x + left, area.y + top, width, height);
    frame.render_widget(Clear, popup);
    let selected = app.menu.item_selection.min(items.len().saturating_sub(1));
    let item_viewport_height = usize::from(height.saturating_sub(5)).max(1);
    let viewport = yoctui_model::centered_viewport_range(
        (!items.is_empty()).then_some(selected),
        items.len(),
        item_viewport_height,
    );
    let title = BoundedScrollIndicator::new(viewport.start, viewport.len(), items.len())
        .title_label(
            (!items.is_empty()).then_some(selected),
            true,
            app.preferences.symbols == SymbolPreference::Unicode,
        )
        .map_or_else(
            || "Yoctui Application Menu".into(),
            |cue| format!("Yoctui Application Menu · {cue}"),
        );
    let themed = app.color_enabled
        && app.preferences.symbols == SymbolPreference::Unicode
        && matches!(
            app.preferences.menu_theme.unwrap_or(app.theme),
            Theme::DarkPro | Theme::MidnightViolet | Theme::VscodeDark
        );
    let menu_base = palette.surface();
    let menu_selected = palette.selected().add_modifier(Modifier::BOLD);
    let outer = Block::default()
        .title(Line::styled(
            title,
            palette.focus().add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(palette.focus())
        .style(menu_base);
    let inner = outer.inner(popup);
    frame.render_widget(outer, popup);
    if themed && width >= 64 {
        crate::retro::stripes(frame, popup.right() - 13, popup.top(), palette);
    }
    if inner.is_empty() {
        return;
    }
    let regions = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(2),
        Constraint::Length(1),
    ])
    .split(inner);
    let groups = yoctui_model::ApplicationMenuGroup::ALL
        .iter()
        .enumerate()
        .map(|(index, group)| {
            if index == app.menu.group_selection {
                Span::styled(
                    format!(" {} ", group.label()),
                    if themed {
                        palette.keycap(palette.focused_border)
                    } else {
                        menu_selected
                    },
                )
            } else {
                Span::styled(
                    format!(" {} ", group.label()),
                    if themed {
                        palette.title_strip()
                    } else {
                        menu_base
                    },
                )
            }
        })
        .collect::<Vec<_>>();
    let prefix = if app.menu.typed_prefix.is_empty() {
        items.get(selected).map_or_else(
            || "Type to jump".into(),
            |item| {
                format!(
                    "{} · {}",
                    item.label,
                    item.disabled_reason.as_deref().unwrap_or("Type to jump")
                )
            },
        )
    } else {
        format!("Jump: {}_", app.menu.typed_prefix)
    };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(groups),
            Line::styled(prefix, menu_base.fg(palette.secondary_foreground)),
        ])
        .style(menu_base),
        regions[0],
    );
    debug_assert_eq!(item_viewport_height, usize::from(regions[1].height).max(1));
    let shortcut_width = items
        .iter()
        .map(|item| Line::from(item.shortcut).width() as u16)
        .max()
        .unwrap_or(10)
        .clamp(10, 22);
    let label_width = (regions[1].width * 44 + 50) / 100;
    let detail_width = regions[1]
        .width
        .saturating_sub(label_width + shortcut_width + 2);
    let rows = items[viewport.clone()]
        .iter()
        .enumerate()
        .map(|(offset, item)| {
            let index = viewport.start + offset;
            let suffix = item
                .disabled_reason
                .as_deref()
                .unwrap_or(item.description.as_str());
            let mut shortcut = Cell::from(item.shortcut.to_owned());
            let mut description = Cell::from(bounded_cell_text(suffix, detail_width));
            if themed && item.enabled() && index != selected {
                shortcut = shortcut.style(
                    Style::default()
                        .fg(palette.informational)
                        .add_modifier(Modifier::BOLD),
                );
                description = description.style(Style::default().fg(palette.secondary_foreground));
            }
            Row::new([
                Cell::from(format!(
                    "{} {}",
                    if index == selected { ">" } else { " " },
                    item.label
                )),
                shortcut,
                description,
            ])
            .style(if index == selected {
                menu_selected
            } else if item.enabled() {
                menu_base
            } else {
                menu_base.add_modifier(Modifier::DIM)
            })
        });
    frame.render_widget(
        Table::new(
            rows,
            [
                Constraint::Percentage(44),
                Constraint::Length(shortcut_width),
                Constraint::Min(1),
            ],
        ),
        regions[1],
    );
    // Only use otherwise empty rows below the last action. Keep the hit
    // regions and scrolling geometry identical for every menu group.
    if item_viewport_height >= viewport.len() + 7
        && let Some(item) = items.get(selected)
    {
        let area = Rect::new(
            regions[1].x + 1,
            regions[1].bottom() - 6,
            regions[1].width - 2,
            5,
        );
        selected_action_detail(frame, area, palette, item);
    }
    frame.render_widget(
        Paragraph::new("Esc/F12 close · Enter open · ↑/↓ select · ←/→ groups").style(if themed {
            menu_base.fg(palette.informational)
        } else {
            menu_base.add_modifier(Modifier::DIM)
        }),
        regions[2],
    );
}

fn selected_action_detail(
    frame: &mut Frame,
    area: Rect,
    p: ThemePalette,
    item: &yoctui_model::MenuItem,
) {
    use yoctui_model::OperatorActionSafety;
    let (kind, tone) = if !item.enabled() {
        ("Unavailable", p.warning)
    } else {
        match item.safety {
            OperatorActionSafety::ReadOnly => ("Read-only", p.informational),
            OperatorActionSafety::ConfirmationRequired => ("Confirmation required", p.warning),
            OperatorActionSafety::DestructiveConfirmation => ("Destructive action", p.error),
        }
    };
    let display = item.disabled_reason.as_deref().unwrap_or(&item.description);
    let title = Line::from(vec![
        Span::styled(format!(" {kind} "), p.keycap(tone)),
        Span::styled(
            format!(" {} ", item.label),
            p.surface().add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(display).wrap(Wrap { trim: true }).block(
            Block::bordered()
                .title(title)
                .border_style(Style::default().fg(tone))
                .style(p.navigation_surface())
                .padding(ratatui::widgets::Padding::horizontal(1)),
        ),
        area,
    );
}
