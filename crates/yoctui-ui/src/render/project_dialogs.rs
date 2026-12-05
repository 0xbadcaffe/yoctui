fn render_project_dialogs(frame: &mut Frame, app: &App, area: Rect) -> bool {
    if let Some(Dialog::SavedEnvironmentReview(plan)) = app.active_dialog() {
        let popup = bounded_dialog_rect(area, 100, 17);
        clear_popup(frame, app, popup);
        let mode = match plan.mode {
            yoctui_model::SavedEnvironmentMode::Start => "Start independent daemon",
            yoctui_model::SavedEnvironmentMode::Attach { .. } => "Attach to existing environment",
            yoctui_model::SavedEnvironmentMode::Restart { .. } => {
                "Restart idle daemon for this environment (other clients will reconnect)"
            }
        };
        let title = if plan.edited_profile {
            "Load build environment"
        } else {
            "Load saved environment"
        };
        let context = if plan.edited_profile {
            "Initialize the selected script and refresh build metadata.\nNo image build will be started.".to_owned()
        } else {
            format!(
                "Historical target: {}\nHistorical machine: {}",
                plan.target,
                plan.machine.as_deref().unwrap_or("not recorded")
            )
        };
        let details = if plan.edited_profile {
            "The selected build configuration supplies recipes, images and settings.\nActive jobs/terminals block replacement."
        } else {
            "Current configuration remains authoritative; MACHINE will not be changed.\nNo saved build, task or log is replayed. Active jobs/terminals block replacement."
        };
        frame.render_widget(Paragraph::new(format!(
            "{mode}\nSource: {}\nBuild: {}\nInit script: {}\n{}\n\n{details}\n\n[y/Enter] Load environment  [n/Esc] Cancel",
            plan.profile.source_dir.display(), plan.profile.build_dir.display(), plan.profile.init_script.display(),
            context
        )).wrap(Wrap { trim: false }).block(dialog_block(app, title, DialogTone::Confirmation)), popup);
        return true;
    } else if matches!(app.active_dialog(), Some(Dialog::BuildCompletion)) {
        build_completion_popup(frame, app, area);
        return true;
    } else if matches!(
        app.active_dialog(),
        Some(Dialog::BuildCancellationConfirmation)
    ) {
        let popup = bounded_dialog_rect(area, 58, 5);
        clear_popup(frame, app, popup);
        frame.render_widget(
            Paragraph::new(
                "Are you sure you want to cancel the build?\n\n[y/Enter] Cancel build  [n/Esc] Keep building",
            )
            .block(dialog_block(
                app,
                "Confirm build cancellation",
                DialogTone::Destructive,
            )),
            popup,
        );
        return true;
    } else if matches!(app.active_dialog(), Some(Dialog::QuitConfirmation)) {
        let popup = bounded_dialog_rect(area, 56, 5);
        clear_popup(frame, app, popup);
        frame.render_widget(
            Paragraph::new(
                "Are you sure you want to exit yoctui?\n\n[y/Enter] Exit yoctui  [n/Esc] Stay",
            )
            .block(dialog_block(app, "Confirm exit", DialogTone::Destructive)),
            popup,
        );
        return true;
    } else if let Some(Dialog::ResolvedBuildRemovalConfirmation { id, target }) =
        app.active_dialog()
    {
        let popup = bounded_dialog_rect(area, 72, 9);
        clear_popup(frame, app, popup);
        frame.render_widget(
            Paragraph::new(format!(
                "Target: {target}\nSaved build: {id}\n\nRemove this resolved failure from Yoctui history?\nBitBake logs and build output will remain untouched.\n\n[y/Enter] Remove history  [n/Esc] Keep history"
            ))
            .block(dialog_block(
                app,
                "Remove resolved build history",
                DialogTone::Destructive,
            ))
            .wrap(Wrap { trim: false }),
            popup,
        );
        return true;
    } else if let Some(Dialog::SignatureTaskPicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 4,
            area.height / 4,
            area.width / 2,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.tasks.len(), popup);
        frame.render_widget(
            Table::new(
                picker.tasks[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, task)| {
                        let index = viewport.start + offset;
                        Row::new([format!(
                            "{} {task}",
                            if index == picker.selection {
                                "▶"
                            } else {
                                " "
                            }
                        )])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [Constraint::Min(1)],
            )
            .header(Row::new(["Authoritative signature tasks"]).style(Style::default().bold()))
            .block(dialog_block(
                app,
                format!("Inspect signatures: {}", picker.recipe.name),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    } else if let Some(Dialog::RecipeTaskPicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 4,
            area.height / 4,
            area.width / 2,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.tasks.len(), popup);
        frame.render_widget(
            Table::new(
                picker.tasks[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, task)| {
                        let index = viewport.start + offset;
                        Row::new([format!(
                            "{} {task}",
                            if index == picker.selection {
                                "▶"
                            } else {
                                " "
                            }
                        )])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [Constraint::Min(1)],
            )
            .header(Row::new(["Authoritative BitBake tasks"]).style(Style::default().bold()))
            .block(dialog_block(
                app,
                format!(
                    "{} task: {}",
                    if picker.force { "Force" } else { "Run" },
                    picker.recipe
                ),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    } else if let Some(Dialog::RecipeTaskLogPicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 5,
            area.height / 4,
            area.width * 3 / 5,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.logs.len(), popup);
        frame.render_widget(
            Table::new(
                picker.logs[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, log)| {
                        let index = viewport.start + offset;
                        Row::new([
                            Cell::from(format!(
                                "{} {}",
                                if index == picker.selection {
                                    "▶"
                                } else {
                                    " "
                                },
                                log.task
                            )),
                            Cell::from(format!("{:?}", log.state)),
                            Cell::from(log.path.display().to_string()),
                        ])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [
                    Constraint::Length(20),
                    Constraint::Length(12),
                    Constraint::Min(20),
                ],
            )
            .header(
                Row::new(["Task", "State", "Authoritative log path"])
                    .style(Style::default().bold()),
            )
            .block(dialog_block(
                app,
                format!("{} retained task logs", picker.recipe),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    } else if let Some(Dialog::ConfigEdit {
        identity: _,
        editor,
    }) = app.active_dialog()
    {
        toml_popup_editor(frame, app, area, "Configuration.toml", editor, None);
        return true;
    } else if let Some(Dialog::ConfigEditConfirmation(request)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 8,
            area.height / 4,
            area.width * 3 / 4,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let palette = ThemePalette::for_app(app);
        let heading = palette.role(palette.heading, Modifier::BOLD);
        let mut lines = vec![
            Line::styled("Destination:", heading),
            Line::styled(
                request.destination.display().to_string(),
                palette.role(palette.syntax_keyword, Modifier::UNDERLINED),
            ),
            Line::default(),
            Line::styled("Exact assignment:", heading),
        ];
        lines.extend(source_preview(&request.assignment, "local.conf", app).lines);
        lines.extend([Line::default(), Line::from("Enter confirms; Esc cancels.")]);
        frame.render_widget(
            Paragraph::new(lines)
                .block(dialog_block(
                    app,
                    "Preview configuration edit",
                    DialogTone::Confirmation,
                ))
                .wrap(Wrap { trim: false }),
            popup,
        );
        return true;
    } else if let Some(Dialog::ConfigComparison(comparison)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 8,
            area.height / 5,
            area.width * 3 / 4,
            area.height * 3 / 5,
        );
        clear_popup(frame, app, popup);
        let palette = ThemePalette::for_app(app);
        let mut lines = crate::config_render::config_field(
            &palette,
            "Variable: ",
            &comparison.variable,
            palette.role(palette.syntax_name, Modifier::BOLD),
        );
        lines.extend(crate::config_render::config_field(
            &palette,
            "Global vs recipe ",
            &comparison.recipe,
            palette.role(palette.syntax_keyword, Modifier::BOLD),
        ));
        for (name, field) in [
            ("Effective: ", &comparison.effective),
            ("Unexpanded: ", &comparison.unexpanded),
        ] {
            use yoctui_model::ConfigComparisonOutcome;
            let tone = match field.outcome {
                ConfigComparisonOutcome::Equal => StatusTone::Success,
                ConfigComparisonOutcome::Different => StatusTone::Warning,
                ConfigComparisonOutcome::Unavailable => StatusTone::Muted,
            };
            lines.push(Line::default());
            lines.extend(crate::config_render::config_field(
                &palette,
                name,
                &format!("{:?}", field.outcome),
                status_tone_style(&palette, tone),
            ));
            let recipe_label = format!("  {}: ", comparison.recipe);
            for (label, value) in [
                ("  global: ", field.global.as_deref()),
                (recipe_label.as_str(), field.recipe.as_deref()),
            ] {
                let style = value.map_or_else(
                    || palette.role(palette.muted, Modifier::DIM),
                    |_| palette.role(palette.syntax_value, Modifier::empty()),
                );
                lines.extend(crate::config_render::config_field(
                    &palette,
                    label,
                    value.unwrap_or("unavailable"),
                    style,
                ));
            }
        }
        lines.extend([Line::default(), Line::from("Enter or Esc closes.")]);
        frame.render_widget(
            Paragraph::new(lines)
                .block(dialog_block(
                    app,
                    "Configuration comparison",
                    DialogTone::Result,
                ))
                .wrap(Wrap { trim: false }),
            popup,
        );
        return true;
    } else if let Some(Dialog::ConfigScopePicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 5,
            area.height / 4,
            area.width * 3 / 5,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.scopes.len(), popup);
        frame.render_widget(
            Table::new(
                picker.scopes[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, scope)| {
                        let index = viewport.start + offset;
                        Row::new([format!(
                            "{} {}",
                            if index == picker.selection {
                                "▶"
                            } else {
                                " "
                            },
                            scope.as_deref().unwrap_or("(global)")
                        )])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [Constraint::Min(20)],
            )
            .header(Row::new(["Variable scope"]).style(Style::default().bold()))
            .block(dialog_block(
                app,
                format!("{} scope", picker.variable),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    } else if let Some(Dialog::ConfigSourcePicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 8,
            area.height / 4,
            area.width * 3 / 4,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.sources.len(), popup);
        frame.render_widget(
            Table::new(
                picker.sources[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, source)| {
                        let index = viewport.start + offset;
                        Row::new([
                            Cell::from(format!(
                                "{} {}",
                                if index == picker.selection {
                                    "▶"
                                } else {
                                    " "
                                },
                                source.operation
                            )),
                            Cell::from(source.path.display().to_string()),
                            Cell::from(
                                source
                                    .line
                                    .map_or_else(|| "—".into(), |line| line.to_string()),
                            ),
                        ])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [
                    Constraint::Length(12),
                    Constraint::Min(20),
                    Constraint::Length(7),
                ],
            )
            .header(
                Row::new(["Operation", "Authoritative source", "Line"])
                    .style(Style::default().bold()),
            )
            .block(dialog_block(
                app,
                format!("{} defining sources", picker.identity.name),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    } else if let Some(Dialog::RecipePatchPicker(picker)) = app.active_dialog() {
        let popup = Rect::new(
            area.width / 5,
            area.height / 4,
            area.width * 3 / 5,
            area.height / 2,
        );
        clear_popup(frame, app, popup);
        let viewport = selected_table_viewport(picker.selection, picker.patches.len(), popup);
        frame.render_widget(
            Table::new(
                picker.patches[viewport.clone()]
                    .iter()
                    .enumerate()
                    .map(|(offset, patch)| {
                        let index = viewport.start + offset;
                        Row::new([format!(
                            "{} {}",
                            if index == picker.selection {
                                "▶"
                            } else {
                                " "
                            },
                            patch.display()
                        )])
                        .style(dialog_selected_style(app, index == picker.selection))
                    }),
                [Constraint::Min(20)],
            )
            .header(Row::new(["Authoritative local patch"]).style(Style::default().bold()))
            .block(dialog_block(
                app,
                format!("{} patch review", picker.recipe),
                DialogTone::Standard,
            )),
            popup,
        );
        return true;
    }
    false
}
