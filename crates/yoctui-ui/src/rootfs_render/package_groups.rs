pub(crate) fn rootfs_workspace_shell(frame: &mut Frame, app: &App, area: Rect) -> Rect {
    let block = pane_block(
        app,
        "Images · Rootfs composition",
        app.focus == FocusTarget::Workspace,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 {
        return inner;
    }
    let tabs = Rect::new(inner.x, inner.y, inner.width, 1);
    frame.render_widget(Paragraph::new(images_tabs_line(app, tabs.width)), tabs);
    Rect::new(
        inner.x,
        inner.y.saturating_add(1),
        inner.width,
        inner.height.saturating_sub(1),
    )
}

pub(crate) fn rootfs_packages_workspace(frame: &mut Frame, app: &App, area: Rect) {
    let body = rootfs_workspace_shell(frame, app, area);
    if body.height == 0 {
        return;
    }
    if let Some(lines) = rootfs_state_lines(app) {
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
        return;
    }
    let Some(composition) = app.rootfs_composition.composition() else {
        return;
    };
    let Some(inventory) = composition.package_inventory() else {
        let reason = match &composition.installed_packages {
            yoctui_model::RootfsAuthority::Unavailable { reason } => reason.as_str(),
            _ => "installed-package authority is unavailable",
        };
        frame.render_widget(
            Paragraph::new(format!(
                "Installed packages unavailable\n{reason}\n\nFilesystem evidence remains separate; press Tab."
            ))
            .wrap(Wrap { trim: false }),
            body,
        );
        return;
    };
    let groups = inventory.grouped(yoctui_model::ROOTFS_PIE_SLICES);
    let layout = yoctui_app::rootfs_chart_layout(app, body.width, body.height)
        .filter(|_| groups.iter().any(|group| group.installed_size_bytes > 0));
    let pie = yoctui_app::RootfsPie::new(
        app,
        inventory,
        &groups,
        layout.is_none().then_some(body.height),
    );
    let Some(layout) = layout else {
        if pie.group.is_some() {
            render_rootfs_legend(frame, app, &pie, body, false);
        } else {
            render_rootfs_package_table(frame, app, inventory, &groups, pie.total, body);
        }
        return;
    };
    let stacked = layout.chart_width == body.width;
    let chart = Rect::new(body.x, body.y, layout.chart_width, layout.chart_height);
    let table = if stacked {
        Rect::new(body.x, chart.bottom(), body.width, layout.table_height)
    } else {
        Rect::new(
            chart.right(),
            body.y,
            body.width - chart.width,
            layout.table_height,
        )
    };
    let selection = Rect::new(body.x, table.bottom(), body.width, layout.selection_height);
    let filesystem = Rect::new(
        body.x,
        selection.bottom(),
        body.width,
        body.bottom() - selection.bottom(),
    );
    render_rootfs_pie(frame, app, &pie, chart);
    render_rootfs_legend(frame, app, &pie, table, true);
    render_rootfs_accessible_selection(frame, app, inventory, &groups, selection);
    render_rootfs_filesystem_preview(frame, app, composition, filesystem);
}

fn rootfs_badge(index: usize) -> char {
    (b'A' + index as u8) as char
}

fn rootfs_percent(bytes: u64, total: u64) -> String {
    if total == 0 {
        return "-".to_owned();
    }
    let points = u128::from(bytes) * 10_000 / u128::from(total);
    if bytes > 0 && points == 0 {
        return "<0.01%".to_owned();
    }
    format!("{}.{:02}%", points / 100, points % 100)
}

fn rootfs_slice_color(app: &App, index: usize, selected: bool) -> Color {
    // Distinct shades for each slice. Letter badges and a raised rim keep
    // selection readable even when the terminal maps colors together.
    let light = matches!(
        app.theme,
        Theme::WhiteClassic | Theme::SoftLight | Theme::VscodeLight
    );
    let colors = if light {
        [
            0x00735f, 0x2456b3, 0xab5700, 0x9337a6, 0x007793, 0xb82051, 0x506810, 0x615782,
        ]
    } else {
        [
            0x51d6ac, 0x659dfc, 0xffb657, 0xcf8fff, 0x5cdfea, 0xff788b, 0xb4d965, 0xa0a9c4,
        ]
    };
    let rgb: u32 = colors[index];
    let base = Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    if selected {
        tint(base, if light { Color::Black } else { Color::White }, 2)
    } else {
        base
    }
}

// Sixteen steps keep adjacent dots in one terminal color run. The palette
// itself supplies the low and high ends for both light and dark themes.
fn tint(base: Color, target: Color, weight: u8) -> Color {
    let Color::Rgb(r, g, b) = base else {
        return base;
    };
    let (tr, tg, tb) = match target {
        Color::White => (255, 255, 255),
        Color::Black => (0, 0, 0),
        Color::Rgb(r, g, b) => (r, g, b),
        _ => return base,
    };
    let w = u16::from(weight.min(16));
    let mix =
        |channel: u8, dest: u8| ((u16::from(channel) * (16 - w) + u16::from(dest) * w) / 16) as u8;
    Color::Rgb(mix(r, tr), mix(g, tg), mix(b, tb))
}

// The light travels across a fixed mask. Geometry is shared with pointer
// picking, so neither a transition nor a different theme moves a click target.
fn ring_shades(base: Color, palette: ThemePalette, selected: bool, frames: u8) -> [Color; 8] {
    std::array::from_fn(|band| {
        let shade = if selected { 2 } else { 5 } - (band / 3) as u8;
        let color = tint(base, palette.background, shade);
        if selected && frames != 0 {
            let wave = 8usize.saturating_sub(usize::from(frames) * 2);
            let power = 6usize.saturating_sub(band.abs_diff(wave) * 2);
            tint(color, palette.primary_foreground, power as u8)
        } else {
            color
        }
    })
}

fn render_rootfs_pie(frame: &mut Frame, app: &App, pie: &yoctui_app::RootfsPie<'_>, area: Rect) {
    let title = if let Some(group) = pie.group {
        format!("{} · Package pie", rootfs_group_label(&group.identity))
    } else if area.width >= 36 {
        "Rootfs packages · installed bytes".into()
    } else {
        "Package pie · bytes".into()
    };
    let block = pane_frame(app, false).title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if pie.total == 0 {
        frame.render_widget(Paragraph::new("No installed bytes").centered(), inner);
        return;
    }
    let inset = yoctui_app::rootfs_chart_inset(app, area.height);
    let plot = inner.inner(ratatui::layout::Margin {
        horizontal: inset * 2,
        vertical: inset,
    });
    let geometry = yoctui_app::RootfsPieGeometry::new(pie, plot.width, plot.height);
    let colors: Vec<_> = (0..pie.slices.len())
        .map(|i| rootfs_slice_color(app, i, i == pie.selected))
        .collect();
    let palette = ThemePalette::for_app(app);
    let frames = if app.reduced_motion {
        0
    } else {
        app.rootfs_pie_frames
    };
    let shades: Vec<_> = colors
        .iter()
        .enumerate()
        .map(|(i, &color)| ring_shades(color, palette, i == pie.selected, frames))
        .collect();
    let buffer = frame.buffer_mut();
    let radius = u32::from(plot.width).min(u32::from(plot.height) * 2);
    let padding = (u32::from(plot.width) - radius) as u16 / 2;
    let radius_squared = (radius * radius).max(1);
    for y in 0..plot.height {
        let dy = (u32::from(y) * 4 + 2).abs_diff(u32::from(plot.height) * 2);
        for x in padding..plot.width - padding {
            if let Some((i, mask)) = geometry.cell(x, y) {
                let dx = (u32::from(x) * 2 + 1).abs_diff(u32::from(plot.width));
                let band = ((dx * dx + dy * dy) * 9 / radius_squared)
                    .saturating_sub(1)
                    .min(7);
                buffer[(plot.x + x, plot.y + y)]
                    .set_char(char::from_u32(0x2800 + u32::from(mask)).unwrap())
                    .set_fg(shades[i][band as usize]);
            }
        }
    }
    for (i, &color) in colors.iter().enumerate() {
        if let Some((x, y)) = geometry.badge(i) {
            let mut style = Style::default().fg(color).add_modifier(Modifier::BOLD);
            if pie.selected == i {
                style = style.add_modifier(Modifier::REVERSED);
            }
            // Clear a little space for the letter only where the whole
            // badge is a click target for this slice.
            if x > 0
                && x + 1 < plot.width
                && [x - 1, x + 1]
                    .iter()
                    .all(|&col| geometry.cell(col, y).is_some_and(|(owner, _)| owner == i))
            {
                for col in [x - 1, x + 1] {
                    buffer[(plot.x + col, plot.y + y)]
                        .set_char(' ')
                        .set_style(style);
                }
            }
            buffer[(plot.x + x, plot.y + y)]
                .set_char(rootfs_badge(i))
                .set_style(style);
        }
    }
    // Only write inside the hole. Compact charts still have the exact legend.
    let percent = rootfs_percent(pie.slices[pie.selected].bytes, pie.total);
    let action = if pie.group.is_some() {
        "‹ Back"
    } else {
        "Enter"
    };
    let size = format_bytes(pie.slices[pie.selected].bytes);
    let center = plot.height / 2;
    for (text, y, color) in [
        (
            percent.as_str(),
            center.saturating_sub(1),
            colors[pie.selected],
        ),
        (size.as_str(), center, palette.heading),
        (action, center + 1, palette.informational),
    ] {
        let len = text.chars().count() as u16;
        let left = plot.width.saturating_sub(len) / 2;
        if (left..left + len)
            .all(|x| geometry.center_contains(x, y) && geometry.cell(x, y).is_none())
        {
            buffer.set_string(
                plot.x + left,
                plot.y + y,
                text,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            );
        }
    }
}

fn render_rootfs_legend(
    frame: &mut Frame,
    app: &App,
    pie: &yoctui_app::RootfsPie<'_>,
    area: Rect,
    chart: bool,
) {
    let drilled = pie.group.is_some();
    let title = if let Some(group) = pie.group {
        if chart {
            let scope = if pie.page.start > 0 {
                "remaining"
            } else {
                "category"
            };
            format!(
                "Packages {}–{}/{} · {} {}",
                pie.page.start + 1,
                pie.page.end,
                pie.count,
                format_bytes(pie.total),
                scope
            )
        } else {
            format!(
                "{} · {} B",
                rootfs_group_label(&group.identity),
                group.installed_size_bytes
            )
        }
    } else {
        format!("Exact composition table · {}", format_bytes(pie.total))
    };
    let share_width = if chart {
        area.width.saturating_sub(48).min(15)
    } else {
        0
    };
    let mut header = vec![if drilled { "Package" } else { "Category" }];
    let mut widths = vec![Constraint::Min(9)];
    if !drilled {
        header.push("Pkgs");
        widths.push(Constraint::Length(4));
    }
    header.extend(["Exact bytes", "%"]);
    widths.extend([Constraint::Length(11), Constraint::Length(7)]);
    if share_width >= 6 {
        header.push("Share");
        widths.push(Constraint::Length(share_width));
    }
    let block = pane_frame(app, false).title(title);
    let inner = block.inner(area);
    // Leave one space between each column and three cells for the marker.
    let name_width = inner
        .width
        .saturating_sub(if share_width >= 6 { share_width + 1 } else { 0 })
        .saturating_sub(20 + if drilled { 0 } else { 5 } + if chart { 3 } else { 0 });
    let rows = pie.slices.iter().enumerate().map(|(i, slice)| {
        let selected = i == pie.selected;
        let mut name = Vec::new();
        if chart {
            let color = rootfs_slice_color(app, i, selected);
            let pointer = if selected { "▸" } else { " " };
            name.push(Span::styled(
                format!("{pointer}{} ", rootfs_badge(i)),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ));
        }
        name.push(Span::raw(crate::primitives::clipped_label(
            slice.name,
            usize::from(name_width),
        )));
        if drilled && chart && i == pie.page.len() {
            let count = format!(" ({})", slice.packages);
            if slice.name.len() + count.len() <= usize::from(name_width) {
                name.push(Span::raw(count));
            }
        }
        let mut cells = vec![Cell::from(Line::from(name))];
        if !drilled {
            cells.push(Cell::from(slice.packages.to_string()));
        }
        cells.extend([
            Cell::from(slice.bytes.to_string()),
            Cell::from(rootfs_percent(slice.bytes, pie.total)),
        ]);
        if share_width >= 6 {
            let palette = ThemePalette::for_app(app);
            cells.push(Cell::from(Line::from(crate::level_bar::level_bar(
                share_width,
                slice.bytes,
                pie.total,
                true,
                Style::default().fg(rootfs_slice_color(app, i, selected)),
                palette.role(palette.disabled, Modifier::DIM),
            ))));
        }
        Row::new(cells).style(selected_style(app, selected))
    });
    frame.render_widget(
        Table::new(rows, widths)
            .header(Row::new(header).style(Style::default().add_modifier(Modifier::BOLD)))
            .block(block),
        area,
    );
    if chart && usize::from(inner.height) >= pie.slices.len() + 5 {
        let slice = &pie.slices[pie.selected];
        let (scope, total, hint) = if let Some(group) = pie.group {
            (
                "category",
                group.installed_size_bytes,
                "PgUp/PgDn page · ←/Esc categories",
            )
        } else {
            (
                "installed bytes",
                pie.total,
                "Enter/→ or click again for packages",
            )
        };
        let color = rootfs_slice_color(app, pie.selected, true);
        let lines = vec![
            Line::styled(
                format!("{}  {}", rootfs_badge(pie.selected), slice.name),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Line::from(format!(
                "{} · {} of {scope}",
                format_bytes(slice.bytes),
                rootfs_percent(slice.bytes, total)
            )),
            Line::from(hint),
        ];
        frame.render_widget(
            Paragraph::new(lines),
            Rect::new(inner.x, inner.bottom() - 3, inner.width, 3),
        );
    }
}

pub(crate) fn render_rootfs_accessible_selection(
    frame: &mut Frame,
    app: &App,
    inventory: &yoctui_model::RootfsPackageInventory,
    groups: &[yoctui_model::RootfsGroupRow],
    area: Rect,
) {
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let selected_group = app
        .rootfs_group_selection
        .as_ref()
        .and_then(|identity| groups.iter().find(|group| &group.identity == identity));
    let mut lines = Vec::new();
    if let Some(group) = selected_group {
        let mut group_state = yoctui_model::CheckboxState::new(
            "rootfs-group",
            format!(
                "{} group · {} packages",
                rootfs_group_label(&group.identity),
                group.package_count
            ),
        );
        group_state.value = yoctui_model::CheckboxValue::Indeterminate;
        lines.push(Line::from(checkbox_text(&group_state, unicode)));
        let selected_position = app
            .rootfs_package_selection
            .as_ref()
            .and_then(|selected| group.members.iter().position(|member| member == selected))
            .unwrap_or(0);
        let visible = usize::from(area.height.saturating_sub(6)).max(2);
        let start = selected_position
            .saturating_sub(visible / 2)
            .min(group.members.len().saturating_sub(visible));
        for identity in group.members.iter().skip(start).take(visible) {
            let Some(package) = inventory
                .packages
                .iter()
                .find(|package| &package.identity == identity)
            else {
                continue;
            };
            let selected = app.rootfs_package_selection.as_ref() == Some(identity);
            let mut row = yoctui_model::CheckboxState::new(
                format!("rootfs-package:{}", package.identity.name),
                format!(
                    "{} · {} B · {} files",
                    package.identity.name, package.installed_size_bytes, package.file_count
                ),
            );
            row.value = if selected {
                yoctui_model::CheckboxValue::Checked
            } else {
                yoctui_model::CheckboxValue::Unchecked
            };
            row.focused = selected;
            lines.push(Line::styled(
                checkbox_text(&row, unicode),
                selected_style(app, selected),
            ));
        }
    }
    let mut ownership =
        yoctui_model::CheckboxState::new("rootfs-ownership", "Filesystem ownership");
    ownership.set_disabled("partial; Tab for evidence");
    lines.push(Line::from(checkbox_text(&ownership, unicode)));
    lines.push(Line::from(
        "Other membership remains inspectable · exact bytes stay authoritative",
    ));
    frame.render_widget(
        Paragraph::new(lines).block(pane_frame(app, false).title(if app.rootfs_package_drilled {
            "Accessible package selection · PgUp/PgDn page · ←/Esc categories"
        } else {
            "Accessible package selection · ↑/↓ category · Enter/→ packages"
        })),
        area,
    );
}
