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
    let total = composition.totals().0.installed_package_bytes;
    let drilled = groups.iter().find(|group| {
        app.rootfs_package_drilled && Some(&group.identity) == app.rootfs_group_selection.as_ref()
    });
    let Some(layout) = yoctui_app::rootfs_chart_layout(app, body.width, body.height)
        .filter(|_| total > 0 && !groups.is_empty())
    else {
        if let Some(group) = drilled {
            let packages = inventory.packages_in_group(group);
            let selected = rootfs_selected_package(app, &packages);
            let visible = yoctui_model::centered_viewport_range(
                Some(selected),
                packages.len(),
                usize::from(body.height.saturating_sub(3)),
            );
            render_rootfs_exact_package_table(frame, app, group, &packages[visible], None, body);
        } else {
            render_rootfs_package_table(frame, app, inventory, &groups, total, body);
        }
        return;
    };
    let (chart_area, table_area, selection_area, filesystem_area) =
        if layout.chart_width == body.width {
            let sections = Layout::vertical([
                Constraint::Length(layout.chart_height),
                Constraint::Length(layout.table_height),
                Constraint::Length(layout.selection_height),
                Constraint::Min(0),
            ])
            .split(body);
            (sections[0], sections[1], sections[2], sections[3])
        } else {
            let sections = Layout::vertical([
                Constraint::Length(layout.chart_height),
                Constraint::Length(layout.selection_height),
                Constraint::Min(0),
            ])
            .split(body);
            let columns =
                Layout::horizontal([Constraint::Length(layout.chart_width), Constraint::Min(0)])
                    .split(sections[0]);
            (columns[0], columns[1], sections[1], sections[2])
        };
    if let Some(group) = drilled {
        let packages = inventory.packages_in_group(group);
        let selected = rootfs_selected_package(app, &packages);
        let page = yoctui_app::rootfs_package_pie_page(selected, packages.len());
        let shown = &packages[page];
        let other = (shown.len() < packages.len()).then(|| {
            let bytes = shown.iter().fold(0u64, |sum, package| {
                sum.saturating_add(package.installed_size_bytes)
            });
            (
                packages.len() - shown.len(),
                group.installed_size_bytes.saturating_sub(bytes),
            )
        });
        let palette = ThemePalette::for_app(app);
        let mut slices = shown
            .iter()
            .enumerate()
            .map(|(index, package)| {
                PieSlice::new(
                    package.identity.name.as_str(),
                    package.installed_size_bytes as f64,
                    rootfs_slice_color(
                        app,
                        rootfs_pie_color(&palette, index),
                        Some(&package.identity) == app.rootfs_package_selection.as_ref(),
                    ),
                )
            })
            .collect::<Vec<_>>();
        if let Some((_, bytes)) = other {
            slices.push(PieSlice::new("Other packages", bytes as f64, palette.muted));
        }
        let title = format!("{} · Package pie", rootfs_group_label(&group.identity));
        render_rootfs_pie(frame, app, chart_area, &title, slices);
        render_rootfs_exact_package_table(frame, app, group, shown, other, table_area);
    } else {
        let chart_title = if chart_area.width >= 36 {
            "Rootfs packages · installed bytes"
        } else {
            "Package pie · bytes"
        };
        let labels = groups
            .iter()
            .map(|group| rootfs_group_label(&group.identity))
            .collect::<Vec<_>>();
        let slices = groups
            .iter()
            .zip(&labels)
            .enumerate()
            .map(|(index, (group, label))| {
                PieSlice::new(
                    label,
                    group.installed_size_bytes as f64,
                    rootfs_slice_color(
                        app,
                        rootfs_group_color(app, group, index),
                        Some(&group.identity) == app.rootfs_group_selection.as_ref(),
                    ),
                )
            })
            .collect();
        render_rootfs_pie(frame, app, chart_area, chart_title, slices);
        render_rootfs_exact_group_table(frame, app, &groups, total, table_area);
    }
    render_rootfs_accessible_selection(frame, app, inventory, &groups, selection_area);
    render_rootfs_filesystem_preview(frame, app, composition, filesystem_area);
}

fn rootfs_selected_package(app: &App, packages: &[&yoctui_model::RootfsInstalledPackage]) -> usize {
    packages
        .iter()
        .position(|package| Some(&package.identity) == app.rootfs_package_selection.as_ref())
        .unwrap_or(0)
}

fn render_rootfs_pie(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    slices: Vec<PieSlice<'_>>,
) {
    let block = pane_frame(app, false).title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let inset = yoctui_app::rootfs_chart_inset(app, area.height);
    frame.render_widget(
        PieChart::new(slices)
            .resolution(Resolution::Braille)
            .show_percentages(false)
            .show_legend(false),
        inner.inner(ratatui::layout::Margin {
            horizontal: inset * 2,
            vertical: inset,
        }),
    );
}

fn rootfs_slice_color(app: &App, color: Color, selected: bool) -> Color {
    let amount = if app.reduced_motion || !selected {
        0
    } else {
        app.rootfs_pie_frames.min(4)
    };
    match color {
        Color::Rgb(r, g, b) if amount > 0 => {
            let lighten = |value| value + ((u16::from(255 - value) * u16::from(amount)) / 8) as u8;
            Color::Rgb(lighten(r), lighten(g), lighten(b))
        }
        _ => color,
    }
}

fn render_rootfs_exact_package_table(
    frame: &mut Frame,
    app: &App,
    group: &yoctui_model::RootfsGroupRow,
    packages: &[&yoctui_model::RootfsInstalledPackage],
    other: Option<(usize, u64)>,
    area: Rect,
) {
    let palette = ThemePalette::for_app(app);
    let amounts = |name: Cell<'static>, bytes: u64| {
        let percent = if group.installed_size_bytes == 0 {
            0
        } else {
            u128::from(bytes) * 10_000 / u128::from(group.installed_size_bytes)
        };
        Row::new([
            name,
            Cell::from(bytes.to_string()),
            Cell::from(format!("{}.{:02}%", percent / 100, percent % 100)),
        ])
    };
    let rows =
        packages
            .iter()
            .enumerate()
            .map(|(index, package)| {
                amounts(
                    Cell::from(Line::from(vec![
                        Span::styled("● ", Style::default().fg(rootfs_pie_color(&palette, index))),
                        Span::raw(package.identity.name.clone()),
                    ])),
                    package.installed_size_bytes,
                )
                .style(selected_style(
                    app,
                    Some(&package.identity) == app.rootfs_package_selection.as_ref(),
                ))
            })
            .chain(other.map(|(count, bytes)| {
                amounts(Cell::from(format!("Other packages ({count})")), bytes)
            }));
    frame.render_widget(
        Table::new(
            rows,
            [
                Constraint::Min(10),
                Constraint::Length(11),
                Constraint::Length(7),
            ],
        )
        .header(
            Row::new(["Package", "Exact bytes", "%"])
                .style(palette.title_strip().add_modifier(Modifier::BOLD)),
        )
        .block(pane_frame(app, false).title(format!(
            "{} · {} B",
            rootfs_group_label(&group.identity),
            group.installed_size_bytes
        ))),
        area,
    );
}

fn rootfs_group_color(app: &App, group: &yoctui_model::RootfsGroupRow, index: usize) -> Color {
    let palette = ThemePalette::for_app(app);
    if group.identity == RootfsGroupIdentity::Other {
        return palette.muted;
    }
    rootfs_pie_color(&palette, index)
}

fn rootfs_pie_color(palette: &ThemePalette, index: usize) -> Color {
    let colors = [
        palette.progress,
        palette.informational,
        palette.warning,
        Color::Magenta,
        Color::Blue,
        palette.muted,
        Color::LightCyan,
        Color::Gray,
    ];
    colors[index % colors.len()]
}

pub(crate) fn render_rootfs_exact_group_table(
    frame: &mut Frame,
    app: &App,
    groups: &[yoctui_model::RootfsGroupRow],
    total: u64,
    area: Rect,
) {
    let rows = groups.iter().enumerate().map(|(index, group)| {
        let selected = app.rootfs_group_selection.as_ref() == Some(&group.identity);
        Row::new([
            Cell::from(Line::from(vec![
                Span::styled(
                    "● ",
                    Style::default().fg(rootfs_group_color(app, group, index)),
                ),
                Span::raw(rootfs_group_label(&group.identity)),
            ])),
            Cell::from(group.package_count.to_string()),
            Cell::from(group.installed_size_bytes.to_string()),
            Cell::from(format!(
                "{}.{:02}%",
                group.percent_basis_points / 100,
                group.percent_basis_points % 100
            )),
        ])
        .style(selected_style(app, selected))
    });
    frame.render_widget(
        Table::new(
            rows,
            [
                Constraint::Min(10),
                Constraint::Length(5),
                Constraint::Length(11),
                Constraint::Length(7),
            ],
        )
        .header(
            Row::new(["Category", "Pkgs", "Exact bytes", "%"])
                .style(Style::default().add_modifier(Modifier::BOLD)),
        )
        .block(pane_frame(app, false).title(format!("Exact composition table · {total} B"))),
        area,
    );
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
        Paragraph::new(lines).block(
            pane_frame(app, false).title("Accessible package selection · Enter zooms · ← back"),
        ),
        area,
    );
}
