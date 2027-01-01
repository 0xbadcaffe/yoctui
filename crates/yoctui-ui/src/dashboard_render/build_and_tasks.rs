fn dashboard_current_build_outcome(app: &App) -> (String, String) {
    if app.is_offline() {
        return ("Offline".into(), "unavailable".into());
    }
    (
        app.build.status.to_string(),
        app.build
            .exit_code
            .map_or_else(|| "none".into(), |code| code.to_string()),
    )
}

fn dashboard_build_status_line(app: &App, width: u16) -> String {
    let (status, exit) = dashboard_current_build_outcome(app);
    let outcome = format!("{status} · Exit code: {exit}");
    let labeled = format!("Build Status  : {outcome}");
    if Line::from(labeled.as_str()).width() <= usize::from(width) {
        labeled
    } else {
        outcome
    }
}

#[allow(dead_code)]
pub(crate) fn dashboard_build_details(
    app: &App,
    projection: &DashboardProjection<'_>,
    width: u16,
) -> String {
    let parse_progress = app.build.parse_current.map_or_else(
        || "not parsing".into(),
        |current| {
            app.build
                .parse_total
                .map_or_else(|| current.to_string(), |total| format!("{current}/{total}"))
        },
    );
    let disk = if projection.health.build_filesystem_sample
        && utilization_percent(
            app.host_telemetry.disk_total_bytes,
            app.host_telemetry.disk_available_bytes,
        )
        .is_some()
    {
        app.host_telemetry
            .disk_available_bytes
            .map_or_else(|| "unavailable".into(), format_bytes)
    } else {
        "unavailable".into()
    };
    let total = app
        .build
        .total
        .map_or_else(|| "—".into(), |total| total.to_string());
    let (status, exit) = dashboard_current_build_outcome(app);
    let machine = app
        .workspace
        .variables
        .get("MACHINE")
        .map_or("unknown", String::as_str);
    let distro = app
        .workspace
        .variables
        .get("DISTRO")
        .map_or("unknown", String::as_str);
    let sstate = &projection.progress.sstate;
    if width >= 70 {
        format!(
            "Exit code: {exit}  Status: {status}  Target: {}  Backend: {}\nParse progress: {parse_progress}  Tasks: {}/{total} (active: {})  Warnings: {}  Errors: {}\nMachine: {machine}  Distro: {distro}  Release: {}\nBuild disk free: {disk}  Environment: {}\nSstate reuse: {} — {}",
            app.build.target.as_deref().unwrap_or("none"),
            app.backend,
            app.build.completed,
            projection.summary.active,
            app.build.warnings,
            app.build.errors,
            app.workspace.release.as_deref().unwrap_or("unknown"),
            projection.health.environment.label(),
            sstate.state.label(),
            sstate.detail.as_deref().unwrap_or("no additional detail"),
        )
    } else {
        // The header already names the target. Repeat it only when the
        // complete value fits alongside the outcome on compact terminals.
        let mut outcome = format!("Exit code: {exit}  Status: {status}");
        let target = app.build.target.as_deref().unwrap_or("none");
        let with_target = format!("{outcome}  Target: {target}");
        if Line::from(with_target.as_str()).width() <= usize::from(width) {
            outcome = with_target;
        }
        let platform = format!("Machine: {machine}  Distro: {distro}");
        let release = app.workspace.release.as_deref().unwrap_or("unknown");
        let disk_release = format!("Disk free: {disk}  Release: {release}");
        format!(
            "{outcome}\nBackend: {}  Parse progress: {parse_progress}\nTasks: {}/{total}  Active: {}  Warnings: {}  Errors: {}\n{}\n{}\nEnvironment: {}  Sstate reuse: {}",
            app.backend,
            app.build.completed,
            projection.summary.active,
            app.build.warnings,
            app.build.errors,
            crate::widgets::bounded_cell_text(&platform, width),
            crate::widgets::bounded_cell_text(&disk_release, width),
            projection.health.environment.label(),
            sstate.state.label(),
        )
    }
}

#[allow(dead_code)]
pub(crate) fn render_dashboard_build(
    frame: &mut Frame,
    app: &App,
    projection: &DashboardProjection<'_>,
    area: Rect,
    now: SystemTime,
) {
    let palette = ThemePalette::for_app(app);
    let block = pane_block(app, "Build Overview", app.focus == FocusTarget::Workspace);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let rows = Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).split(inner);
    render_build_summary(frame, app, rows[0], now);
    if rows[1].width < 64 || area.height > 9 {
        frame.render_widget(
            Paragraph::new(dashboard_build_details(app, projection, rows[1].width)),
            rows[1],
        );
        return;
    }
    let columns =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).split(rows[1]);
    let selected = app
        .tasks
        .values()
        .min_by_key(|task| (&task.recipe, &task.task));
    let task = selected.map_or_else(
        || "none".into(),
        |task| format!("{}:{}", task.recipe, task.task),
    );
    let field = |label, value: &str, tone| {
        Line::from(vec![
            Span::styled(label, Style::default().fg(palette.secondary_foreground)),
            Span::styled(
                value.to_owned(),
                Style::default().fg(tone).add_modifier(Modifier::BOLD),
            ),
        ])
    };
    let current = vec![
        field(
            "Current Build : ",
            app.build.target.as_deref().unwrap_or("none"),
            palette.informational,
        ),
        field("Current Task  : ", &task, palette.primary_foreground),
        Line::styled(
            dashboard_build_status_line(app, columns[0].width.saturating_sub(1)),
            if app.is_offline() {
                palette.role(palette.warning, Modifier::BOLD)
            } else {
                build_status_style(app)
            },
        ),
        field(
            "Daemon Status : ",
            header::daemon_status_label(app.daemon.status),
            palette.accent,
        ),
        Line::from(vec![
            Span::styled(
                format!("Warnings: {}  ", app.build.warnings),
                Style::default().fg(if app.build.warnings > 0 {
                    palette.warning
                } else {
                    palette.muted
                }),
            ),
            Span::styled(
                format!("Errors: {}", app.build.errors),
                Style::default().fg(if app.build.errors > 0 {
                    palette.error
                } else {
                    palette.muted
                }),
            ),
        ]),
    ];
    let right = Rect {
        x: columns[1].x.saturating_add(1),
        width: columns[1].width.saturating_sub(1),
        ..columns[1]
    };
    frame.render_widget(
        Paragraph::new(current).block(
            Block::default()
                .borders(Borders::RIGHT)
                .border_style(palette.role(palette.inactive_border, Modifier::empty())),
        ),
        columns[0],
    );
    let recent = projection.recent_work.first().copied();
    let result = recent.map_or_else(
        || "No retained build or job".into(),
        |row| dashboard_recent_work_line(row, now),
    );
    let detail = recent.map_or_else(
        || "History appears after a build or job".into(),
        command_center_context_line,
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(
                "Last Build / Job",
                palette
                    .title_strip()
                    .fg(palette.informational)
                    .add_modifier(Modifier::BOLD),
            ),
            Line::from(result),
            Line::styled(detail, Style::default().fg(palette.secondary_foreground)),
        ])
        .wrap(Wrap { trim: false }),
        right,
    );
}

#[allow(dead_code)]
pub(crate) fn dashboard_task_rows(app: &App) -> Vec<(&yoctui_model::TaskInfo, Option<bool>)> {
    let mut active = app.tasks.values().collect::<Vec<_>>();
    active.sort_by(|left, right| {
        (left.recipe.as_str(), left.task.as_str())
            .cmp(&(right.recipe.as_str(), right.task.as_str()))
    });
    let mut rows = active
        .into_iter()
        .map(|task| (task, None))
        .collect::<Vec<_>>();
    rows.extend(
        app.completed_tasks
            .iter()
            .rev()
            .map(|completed| (&completed.task, Some(completed.success))),
    );
    rows
}

#[allow(dead_code)]
pub(crate) fn render_dashboard_tasks(frame: &mut Frame, app: &App, area: Rect) {
    let tasks = dashboard_task_rows(app);
    let block = Block::default()
        .title(format!(
            "Active Tasks · {} active · {} retained complete · F2 details",
            app.tasks.len(),
            app.completed_tasks.len()
        ))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    if tasks.is_empty() {
        frame.render_widget(
            Paragraph::new(
                "No active task events. Start a build with B or inspect recent work with F3.",
            ),
            inner,
        );
        return;
    }
    let start = app.task_progress_scroll.min(tasks.len().saturating_sub(1));
    let rows = Layout::vertical(
        tasks[start..]
            .iter()
            .take(usize::from(inner.height))
            .map(|_| Constraint::Length(1))
            .collect::<Vec<_>>(),
    )
    .split(inner);
    let palette = ThemePalette::for_app(app);
    for ((task, completed), row) in tasks[start..]
        .iter()
        .take(rows.len())
        .zip(rows.iter().copied())
    {
        let progress = if completed.is_some() {
            100
        } else {
            task.progress.unwrap_or(0).min(100)
        };
        let style = if *completed == Some(false) {
            palette.role(palette.error, Modifier::BOLD | Modifier::UNDERLINED)
        } else if progress >= 100 {
            palette.role(palette.success, Modifier::BOLD)
        } else if progress >= 75 {
            palette.role(palette.warning, Modifier::BOLD)
        } else {
            palette.role(palette.progress, Modifier::BOLD)
        };
        let status = match completed {
            Some(true) => Line::styled("complete", style),
            Some(false) => Line::styled("failed", style),
            None if task.progress.is_some() => crate::level_bar::task(app, progress, style),
            None => Line::styled(format!("active {}", task_activity(app, None)), style),
        };
        let columns = Layout::horizontal([Constraint::Min(1), Constraint::Length(18)]).split(row);
        let identity = format!(" {}:{}", task.recipe, task.task);
        frame.render_widget(
            Paragraph::new(bounded_cell_text(&identity, columns[0].width)).style(style),
            columns[0],
        );
        frame.render_widget(status, columns[1]);
    }
}
