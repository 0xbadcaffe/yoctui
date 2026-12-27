pub(crate) fn navigator_badge(app: &App, destination: WorkspaceDestination) -> String {
    match destination {
        WorkspaceDestination::Tasks => {
            let active = app
                .tasks
                .values()
                .filter(|task| task.state == TaskState::Active)
                .count();
            if active > 0 {
                format!(" {active}")
            } else {
                String::new()
            }
        }
        WorkspaceDestination::Errors => {
            if app.build.errors > 0 {
                format!(" {}", app.build.errors)
            } else {
                String::new()
            }
        }
        WorkspaceDestination::Logs if app.logs.paused_len.is_some() => " PAUSE".into(),
        WorkspaceDestination::Logs if app.logs.follow && !app.is_offline() => " LIVE".into(),
        WorkspaceDestination::Devtool => {
            if app.devtool_statuses.is_empty() {
                String::new()
            } else {
                format!(" {}", app.devtool_statuses.len())
            }
        }
        _ => String::new(),
    }
}

pub(crate) fn project_tree_child(
    app: &App,
    label: &str,
    marker: &str,
    width: usize,
    selected: bool,
    palette: ThemePalette,
) -> Line<'static> {
    let content_width = width.saturating_sub(4);
    let label = label.chars().take(content_width).collect::<String>();
    let row = format!("  {marker} {label:<content_width$}");
    if selected {
        Line::styled(
            row,
            selection_style(app, true, pane_has_focus(app, FocusTarget::Navigator)),
        )
    } else {
        Line::from(vec![
            Span::styled(
                format!("  {marker} "),
                palette.role(palette.warning, Modifier::BOLD),
            ),
            Span::raw(format!("{label:<content_width$}")),
        ])
    }
}

pub(crate) fn project_tree_group(
    label: &str,
    width: usize,
    palette: ThemePalette,
) -> Line<'static> {
    Line::styled(
        format!("▾ {label:<width$}", width = width.saturating_sub(2)),
        palette.role(palette.warning, Modifier::BOLD),
    )
}

pub(crate) fn literal_project_navigator(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    task_rows: &[TaskRowRef<'_>],
) {
    let palette = ThemePalette::for_app(app);
    let block = pane_block(app, "Navigator", app.focus == FocusTarget::Navigator)
        .style(palette.navigation_surface());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let sections = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).split(inner);
    let width = usize::from(sections[0].width);
    let selected_screen = app.navigator_screen();
    let mut lines = Vec::new();

    lines.push(project_tree_group("Layers", width, palette));
    if app.workspace.layers.is_empty() {
        lines.push(project_tree_child(
            app,
            "discovering…",
            "▱",
            width,
            selected_screen == Screen::Layers,
            palette,
        ));
    } else {
        for (index, layer) in app.workspace.layers.iter().take(7).enumerate() {
            lines.push(project_tree_child(
                app,
                &layer.name,
                "▱",
                width,
                selected_screen == Screen::Layers && index == app.layer_selection,
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Recipes", width, palette));
    if app.workspace.recipes.is_empty() {
        lines.push(project_tree_child(
            app,
            "discovering…",
            "▸",
            width,
            selected_screen == Screen::Recipes,
            palette,
        ));
    } else {
        for (index, recipe) in app.workspace.recipes.iter().take(3).enumerate() {
            lines.push(project_tree_child(
                app,
                &recipe.name,
                "▸",
                width,
                selected_screen == Screen::Recipes && index == app.recipe_selection,
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Images", width, palette));
    if app.available_images.is_empty() {
        lines.push(project_tree_child(
            app,
            "none discovered",
            "▱",
            width,
            selected_screen == Screen::Images,
            palette,
        ));
    } else {
        for image in app.available_images.iter().take(2) {
            lines.push(project_tree_child(
                app,
                image,
                "▱",
                width,
                selected_screen == Screen::Images
                    && app.build.target.as_deref() == Some(image.as_str()),
                palette,
            ));
        }
    }

    lines.push(project_tree_group("Tasks", width, palette));
    for (label, screen) in [
        ("Build", Screen::Tasks),
        ("Workbench", Screen::Workbench),
        ("Performance", Screen::BuildPerformance),
        ("Test", Screen::Testing),
        ("QA", Screen::Qa),
        ("Devtool", Screen::Devtool),
        ("Wic", Screen::Images),
        ("SDK", Screen::Sdk),
        ("Security", Screen::Security),
        ("Utility", Screen::Maintenance),
    ] {
        lines.push(project_tree_child(
            app,
            label,
            "▱",
            width,
            selected_screen == screen,
            palette,
        ));
    }

    lines.push(project_tree_group("Tools", width, palette));
    lines.push(project_tree_child(
        app,
        "Diff tool",
        "▱",
        width,
        app.navigator_compatibility_destination() == WorkspaceDestination::DiffTool,
        palette,
    ));
    lines.push(project_tree_child(
        app,
        "GitUI",
        "▱",
        width,
        app.navigator_compatibility_destination() == WorkspaceDestination::GitUi,
        palette,
    ));
    lines.push(project_tree_group("Targets", width, palette));
    let machine = app
        .workspace
        .variables
        .get("MACHINE")
        .map_or("unknown", String::as_str);
    lines.push(project_tree_child(app, machine, "▱", width, false, palette));
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }),
        sections[0],
    );

    let layer = app
        .workspace
        .layers
        .get(app.layer_selection)
        .map_or("--", |layer| layer.name.as_str());
    let job = app
        .daemon
        .jobs
        .last()
        .map_or_else(|| "--".into(), |job| job.id.to_string());
    let pid = task_rows
        .get(app.task_progress_scroll)
        .and_then(|row| match row {
            TaskRowRef::Task { task, .. } => task.pid,
            TaskRowRef::WaitingSummary(_) => None,
        });
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("L:", palette.role(palette.warning, Modifier::BOLD)),
            Span::raw(format!(" {layer}  ")),
            Span::styled("R:", palette.role(palette.success, Modifier::BOLD)),
            Span::raw(format!(" {job}  ")),
            Span::styled("P:", palette.role(palette.informational, Modifier::BOLD)),
            Span::raw(pid.map_or_else(|| "--".into(), |pid| pid.to_string())),
        ])),
        sections[1],
    );
}
