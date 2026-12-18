fn render_build_context(
    frame: &mut Frame,
    app: &App,
    row: Rect,
    now: SystemTime,
    palette: &ThemePalette,
) {
    let compact = row.width < 98;
    let target = app.build.target.as_deref().unwrap_or("not selected");
    let total = app
        .build
        .total
        .map_or_else(|| "—".into(), |total| total.to_string());
    let elapsed = app
        .build_summary_at(now)
        .elapsed
        .map_or_else(|| "--:--:--".into(), format_duration);
    let tasks = format!("{}/{total}", app.build.completed);
    let workers = app.active_worker_count().map_or_else(
        || {
            if compact {
                "n/a".into()
            } else {
                "unavailable".into()
            }
        },
        |count| count.to_string(),
    );
    let metric_style = palette.role(palette.primary_foreground, Modifier::BOLD);
    let mut metrics = Vec::new();
    for (label, value) in [
        ("Tasks: ", tasks),
        (if compact { "Time: " } else { "Elapsed: " }, elapsed),
        ("Workers: ", workers),
    ] {
        if !metrics.is_empty() {
            metrics.push(if compact {
                Span::raw(" ")
            } else {
                header_separator(palette)
            });
        }
        metrics.extend(header_field(palette, label, value, metric_style));
    }
    let metrics = Line::from(metrics);
    let target_label = "Target: ";
    let target_budget =
        usize::from(row.width).saturating_sub(metrics.width() + target_label.len() + 2);
    let mut context = header_field(
        palette,
        target_label,
        bounded_cell_text(target, target_budget as u16),
        palette.role(palette.informational, Modifier::BOLD),
    )
    .to_vec();
    if let Some(path) = app
        .workspace
        .source_dir
        .as_deref()
        .or(app.workspace.build_dir.as_deref())
    {
        let path_label = "Workspace: ";
        let path_budget = usize::from(row.width).saturating_sub(
            metrics.width() + context.iter().map(Span::width).sum::<usize>() + 5 + path_label.len(),
        );
        if path_budget >= 12 {
            context.push(header_separator(palette));
            context.extend(header_field(
                palette,
                path_label,
                bounded_cell_text(&path.to_string_lossy(), path_budget as u16),
                palette.role(palette.secondary_foreground, Modifier::DIM),
            ));
        }
    }
    render_header_columns(frame, row, context, metrics);
}
