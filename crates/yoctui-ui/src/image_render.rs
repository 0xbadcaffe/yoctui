//! Image render.
use super::*;

pub(crate) fn images_workspace(frame: &mut Frame, app: &App, area: Rect) {
    match app.images_view {
        ImagesView::Artifacts => image_artifacts_workspace(frame, app, area),
        ImagesView::RootfsPackages => rootfs_packages_workspace(frame, app, area),
        ImagesView::RootfsFilesystem => rootfs_filesystem_workspace(frame, app, area),
        ImagesView::SystemdServices => rootfs_systemd_workspace(frame, app, area),
        ImagesView::SystemDbus => rootfs_dbus_workspace(frame, app, area),
        ImagesView::UdevRules => rootfs_udev_workspace(frame, app, area),
    }
}

pub(crate) fn images_tabs_line(app: &App, width: u16) -> Line<'static> {
    let tabs = yoctui_app::image_tabs(width).flat_map(|(view, label, separator)| {
        let style = if app.images_view == view {
            selected_style(app, true)
        } else {
            Style::default()
        };
        [Span::styled(label, style), Span::raw(separator)]
    });
    Line::from(tabs.collect::<Vec<_>>())
}

// Many deployed artifacts share a long machine prefix. Keep the extension
// and the end of the build identifier visible without splitting graphemes.
pub(crate) fn artifact_filename(mut file: String, width: u16) -> String {
    use unicode_width::UnicodeWidthStr;
    file.retain(|c| !c.is_control());
    if file.width() <= usize::from(width) {
        return file;
    }
    let tail_budget = usize::from((width / 2).min(20));
    let span = Span::raw(&file);
    let mut skip = file.width() - tail_budget;
    let mut offset = 0;
    for grapheme in span.styled_graphemes(Style::default()) {
        if skip == 0 {
            break;
        }
        skip = skip.saturating_sub(grapheme.symbol.width());
        offset += grapheme.symbol.len();
    }
    let tail = &file[offset..];
    let mut name = crate::widgets::bounded_cell_text(&file, width - tail.width() as u16);
    name.push_str(tail);
    name
}

fn artifact_context(app: &App, width: u16) -> [Line<'static>; 2] {
    use crate::widgets::bounded_cell_text;
    use unicode_width::UnicodeWidthStr;

    let palette = ThemePalette::for_app(app);
    let accent = palette.role(palette.heading, Modifier::BOLD);
    let machine = app
        .workspace
        .variables
        .get("MACHINE")
        .map_or("unavailable", String::as_str);
    let target = app.build.target.as_deref().unwrap_or("not selected");
    let (machine_label, target_label) = if width >= 60 {
        ("Machine ", "  Target ")
    } else {
        ("", " · ")
    };
    let budget = width.saturating_sub((machine_label.width() + target_label.width()) as u16);
    // Let either name use the other one's spare cells.
    let machine_width = machine.width().min(usize::from(budget)) as u16;
    let target_width = target.width().min(usize::from(budget)) as u16;
    let split = machine_width.min((budget / 2).max(budget - target_width));
    let context = Line::from(vec![
        Span::styled(machine_label, accent),
        Span::raw(bounded_cell_text(machine, split)),
        Span::styled(target_label, accent),
        Span::raw(bounded_cell_text(target, budget - split)),
    ]);

    // The model refreshes the candidate list on metadata and environment changes.
    // Re-scanning and sorting all BitBake recipes here slowed every redraw.
    let mut actions = Line::default();
    let mut hint = |key: &str, label: &str| {
        let gap = if actions.spans.is_empty() { "" } else { "  " };
        if actions.width() + gap.len() + key.width() + 1 + label.width() <= usize::from(width) {
            actions.push_span(gap);
            actions.push_span(Span::styled(key.to_owned(), accent));
            actions.push_span(format!(" {label}"));
        }
    };
    if app.image_artifact_searching {
        hint("Enter", "Finish search");
        hint("Ctrl+u", "Clear");
    } else {
        if app.build_environment.connected() {
            use yoctui_model::ClientMetadataStatus as Metadata;
            match &app.daemon.metadata {
                Metadata::Connecting | Metadata::Loading if app.available_images.is_empty() => {
                    hint("i", "Loading recipes…");
                }
                Metadata::Failed(_) if app.available_images.is_empty() => {
                    hint("i", "Recipe scan failed");
                }
                _ => hint(
                    "i",
                    &format!("Select image ({})", app.available_images.len()),
                ),
            }
            hint("b", "Review build");
        }
        if app.image_artifact_selection.is_some() {
            hint("Enter", "Open");
        }
        hint("Alt+r", "Refresh");
        hint("/", "Search");
    }
    [context, actions]
}

pub(crate) fn image_artifacts_workspace(frame: &mut Frame, app: &App, area: Rect) {
    let filtered = app.filtered_image_artifacts();
    let filtered_selection = filtered
        .iter()
        .position(|artifact| app.image_artifact_selection.as_ref() == Some(&artifact.identity));
    let width = area.width.saturating_sub(2);
    let mut lines = vec![images_tabs_line(app, width)];
    lines.extend(artifact_context(app, width));
    lines.push(search_line(
        app,
        &app.image_artifact_query,
        app.image_artifact_searching,
        filtered_selection,
        filtered.len(),
        SearchNavigation::Results,
        SearchExit::Done,
        area.width.saturating_sub(2),
    ));
    match &app.image_artifacts {
        ImageArtifactInventoryState::NotLoaded if app.waiting_for_image_machine() => {
            lines.push(Line::from("Waiting for BitBake to report MACHINE…"));
        }
        ImageArtifactInventoryState::NotLoaded => {
            lines.push(Line::from("Artifacts not loaded. Press Alt+r to scan."));
        }
        ImageArtifactInventoryState::Loading { .. } => {
            lines.push(Line::from("Loading deployed image artifacts…"));
        }
        ImageArtifactInventoryState::AvailableEmpty { .. } => {
            lines.push(Line::from(
                "No deployed image artifacts were found in DEPLOY_DIR_IMAGE.",
            ));
        }
        ImageArtifactInventoryState::Failed { message, .. } => {
            lines.push(Line::from(format!("Artifact scan failed: {message}")));
        }
        ImageArtifactInventoryState::Available { .. }
        | ImageArtifactInventoryState::Partial { .. } => {
            let block = pane_block(app, "Images", app.focus == FocusTarget::Workspace);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            if let ImageArtifactInventoryState::Partial { limitations, .. } = &app.image_artifacts {
                lines.push(Line::from(format!(
                    "Partial inventory: {} limitation(s); inspect selected row.",
                    limitations.len()
                )));
            }
            let header_height = (lines.len() as u16).min(inner.height);
            frame.render_widget(
                Paragraph::new(lines),
                Rect::new(inner.x, inner.y, inner.width, header_height),
            );
            let table_area = Rect::new(
                inner.x,
                inner.y.saturating_add(header_height),
                inner.width,
                inner.height.saturating_sub(header_height),
            );
            if filtered.is_empty() {
                frame.render_widget(
                    Paragraph::new("No artifacts match the active search."),
                    table_area,
                );
                return;
            }
            let capacity = usize::from(table_area.height.saturating_sub(1));
            let viewport =
                yoctui_model::centered_viewport_range(filtered_selection, filtered.len(), capacity);
            let show_time = table_area.width >= 52;
            let show_kind = table_area.width >= 90;
            let show_image = table_area.width >= 112;
            let mut titles = vec!["File", "Size (B)"];
            let mut widths = vec![Constraint::Min(12), Constraint::Length(11)];
            if show_time {
                titles.push("Modified (local)");
                widths.push(Constraint::Length(25));
            }
            if show_kind {
                titles.push("Kind");
                widths.push(Constraint::Length(16));
            }
            if show_image {
                titles.push("Image target");
                widths.push(Constraint::Length(24));
            }
            let file_width = widths
                .iter()
                .fold(table_area.width, |remaining, constraint| match constraint {
                    Constraint::Length(cells) => remaining.saturating_sub(cells + 1),
                    _ => remaining,
                });
            let rows = filtered[viewport].iter().map(|artifact| {
                let selected = app.image_artifact_selection.as_ref() == Some(&artifact.identity);
                let size = artifact
                    .size_bytes
                    .available()
                    .map_or_else(|| "unavailable".into(), |size| size.to_string());
                let file = artifact.identity.path.file_name().map_or_else(
                    || "unavailable".into(),
                    |name| name.to_string_lossy().into_owned(),
                );
                let mut cells = vec![artifact_filename(file, file_width), size];
                if show_time {
                    cells.push(super::image_inspector::image_artifact_timestamp(
                        artifact.modified_unix_seconds.available().copied(),
                    ));
                }
                if show_kind {
                    cells.push(artifact.kind.label().into());
                }
                if show_image {
                    cells.push(artifact.identity.image.clone());
                }
                Row::new(cells)
                    .height(1)
                    .style(selected_style(app, selected))
            });
            frame.render_widget(
                Table::new(rows, widths).header(Row::new(titles)),
                table_area,
            );
            return;
        }
    };
    frame.render_widget(
        Paragraph::new(lines)
            .block(pane_block(
                app,
                "Images",
                app.focus == FocusTarget::Workspace,
            ))
            .wrap(Wrap { trim: false }),
        area,
    );
}

pub(crate) fn rootfs_state_lines(app: &App) -> Option<Vec<Line<'static>>> {
    let lines = match &app.rootfs_composition {
        RootfsCompositionState::NotLoaded => vec![
            Line::from("Rootfs composition is not loaded."),
            Line::from("Select an artifact, then press p or Enter."),
        ],
        RootfsCompositionState::Loading { request } => vec![Line::from(format!(
            "Loading rootfs composition for {}…",
            request.image.image
        ))],
        RootfsCompositionState::Unavailable { reason, .. } => vec![
            Line::from("Rootfs composition unavailable."),
            Line::from(reason.clone()),
        ],
        RootfsCompositionState::Failed { message, .. } => vec![
            Line::from("Rootfs composition failed."),
            Line::from(message.clone()),
        ],
        RootfsCompositionState::AvailableEmpty { request, .. } => vec![
            Line::from(format!(
                "Rootfs composition for {} is empty.",
                request.image.image
            )),
            Line::from("No installed packages or filesystem entries were reported."),
        ],
        RootfsCompositionState::LoadingDetails { .. }
        | RootfsCompositionState::Available { .. }
        | RootfsCompositionState::Partial { .. } => {
            return None;
        }
    };
    Some(lines)
}
