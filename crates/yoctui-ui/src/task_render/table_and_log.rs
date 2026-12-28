pub(crate) fn render_task_table(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    rows: &[TaskRowRef<'_>],
    now: SystemTime,
) {
    let target = app.build.target.as_deref().unwrap_or("not selected");
    let title = if app.screen == Screen::Dashboard || (area.width == 89 && area.height == 17) {
        "Tasks: Build".into()
    } else {
        format!("Tasks: {target} · {}", task_filter_summary(app))
    };
    let block = pane_block(app, &title, app.focus == FocusTarget::Workspace);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let summary_height = if app.screen == Screen::Dashboard {
        inner.height.min(4)
    } else {
        inner.height.min(2)
    };
    let sections =
        Layout::vertical([Constraint::Length(summary_height), Constraint::Min(1)]).split(inner);
    render_build_summary(frame, app, sections[0], now);
    let table_area = sections[1];
    let visible_rows = usize::from(table_area.height.saturating_sub(1)).max(1);
    let selected = app.task_progress_scroll.min(rows.len().saturating_sub(1));
    let viewport_start = selected
        .saturating_sub(visible_rows / 2)
        .min(rows.len().saturating_sub(visible_rows));
    let columns = task_table_columns(area.width, rows);
    let show_elapsed_in_progress = !columns.contains(&TaskTableColumn::Elapsed);
    let focused = pane_has_focus(app, FocusTarget::Workspace);
    let palette = ThemePalette::for_app(app);
    let table_rows = rows
        .iter()
        .enumerate()
        .skip(viewport_start)
        .take(visible_rows)
        .map(|(index, row)| {
            let selected = index == app.task_progress_scroll;
            let state = match row {
                TaskRowRef::WaitingSummary(_) => TaskState::Waiting,
                TaskRowRef::Task { state, .. } => *state,
            };
            Row::new(columns.iter().map(|column| {
                task_table_cell(
                    app,
                    row,
                    *column,
                    now,
                    show_elapsed_in_progress,
                    selected && focused,
                )
            }))
            .style(if index % 2 == 1 && !selected {
                palette
                    .navigation_surface()
                    .patch(task_table_row_style(app, state, false))
            } else {
                task_table_row_style(app, state, selected)
            })
        });
    let constraints = columns
        .iter()
        .map(|column| match column {
            TaskTableColumn::Progress if area.width < 84 => Constraint::Length(20),
            _ => column.constraint(),
        })
        .collect::<Vec<_>>();
    let headers = columns
        .iter()
        .map(|column| column.header())
        .collect::<Vec<_>>();
    frame.render_widget(
        Table::new(table_rows, constraints).header(
            Row::new(headers).style(
                palette
                    .title_strip()
                    .fg(palette.informational)
                    .add_modifier(Modifier::BOLD),
            ),
        ),
        table_area,
    );
    if rows.is_empty()
        && table_area.height >= 5
        && table_area.width >= 48
        && app.screen == Screen::Tasks
    {
        let (title, hint) = if !app.tasks.is_empty() || !app.completed_tasks.is_empty() {
            ("No tasks match the current view", "Check the task filters.")
        } else if app.is_offline() {
            ("No live task data", "Connect a daemon to follow a build.")
        } else if app.build.status == BuildStatus::Idle {
            (
                "No build in progress",
                "Alt+b  Build options     F3  Job history",
            )
        } else {
            ("No task events to display", "F3  Job history")
        };
        let y = crate::retro::empty_console(frame, app, table_area);
        frame.render_widget(
            Paragraph::new(vec![
                Line::styled(
                    title,
                    Style::default()
                        .fg(palette.informational)
                        .add_modifier(Modifier::BOLD),
                ),
                Line::styled(hint, Style::default().fg(palette.secondary_foreground)),
            ])
            .centered(),
            Rect::new(table_area.x, y, table_area.width, 2),
        );
    }
}

pub(crate) fn render_task_log(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    selected: Option<&TaskRowRef<'_>>,
) {
    let context = match selected {
        Some(TaskRowRef::Task { task, .. }) => {
            format!("{} ({})", task.task, task.recipe)
        }
        Some(TaskRowRef::WaitingSummary(_)) => "waiting tasks".into(),
        None => "no task selected".into(),
    };
    if area.width < 53 {
        let palette = ThemePalette::for_app(app);
        let activity = compact_log_activity(app, area.width.saturating_sub(17));
        let title = format!("Log Viewer · {activity}");
        let block = pane_block(app, &title, false);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.is_empty() {
            return;
        }
        let context_area = Rect { height: 1, ..inner };
        frame.render_widget(
            Paragraph::new(bounded_cell_text(&context, inner.width)).style(
                palette
                    .title_strip()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            context_area,
        );
        let logs_area = Rect {
            y: inner.y + 1,
            height: inner.height - 1,
            ..inner
        };
        yocto_logs::render(
            frame,
            logs_area,
            Text::from(matching_task_logs_ref(
                app,
                selected,
                usize::from(logs_area.height),
            )),
            Block::default(),
            true,
        );
        return;
    }
    let activity = compact_log_activity(app, area.width.saturating_sub(24));
    let title = format!("Log Viewer — {context} · {activity}");
    let limit = usize::from(area.height.saturating_sub(2)).max(1);
    yocto_logs::render(
        frame,
        area,
        Text::from(matching_task_logs_ref(app, selected, limit)),
        pane_block(app, &title, false),
        true,
    );
}
