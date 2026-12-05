pub(crate) fn config_inspector(app: &App) -> Text<'static> {
    config_details(
        app,
        config_variables(app).get(app.config_selection).copied(),
        false,
    )
}

fn config_details(app: &App, selected: Option<(&String, &String)>, compact: bool) -> Text<'static> {
    let palette = ThemePalette::for_app(app);
    let name_style = palette.role(palette.syntax_name, Modifier::BOLD);
    let value_style = palette.role(palette.syntax_value, Modifier::empty());
    let mut lines = Vec::new();
    if let Some((name, summary_value)) = selected {
        let identity = VariableIdentity {
            name: name.clone(),
            recipe: app.config_scope.clone(),
        };
        let state = config_detail_state(app, &identity);
        if let ConfigDetailState::Loaded(detail) = state {
            if !compact {
                lines.extend(config_field(&palette, "Variable: ", name, name_style));
                lines.extend(config_field(
                    &palette,
                    "Scope: ",
                    identity.recipe.as_deref().unwrap_or("global"),
                    name_style,
                ));
            }
            lines.extend(config_variable_details(&palette, detail, compact));
        } else {
            lines.extend(config_field(&palette, "Variable: ", name, name_style));
            lines.extend(config_field(
                &palette,
                "Effective summary: ",
                summary_value,
                value_style,
            ));
            if matches!(state, ConfigDetailState::Unloaded) {
                lines.extend(config_field(
                    &palette,
                    "Scope: ",
                    identity.recipe.as_deref().unwrap_or("global"),
                    name_style,
                ));
            }
            let hint = match state {
                ConfigDetailState::Unloaded => "Detail not loaded; press Enter to inspect.".into(),
                ConfigDetailState::Loading => "Loading authoritative detail…".into(),
                ConfigDetailState::Failed(error) => {
                    format!("Detail unavailable: {error}\nPress Enter to retry.")
                }
                ConfigDetailState::Loaded(_) => unreachable!(),
            };
            lines.push(Line::default());
            lines.extend(hint.lines().map(|line| {
                Line::styled(line.to_owned(), config_detail_state_style(&palette, state))
            }));
            lines.push(Line::default());
        }
    } else {
        let state = if app.workspace.variables.is_empty() {
            "No configuration variables supplied by the backend."
        } else {
            "No configuration variables match the active search."
        };
        lines.push(Line::styled(
            state,
            palette.role(palette.muted, Modifier::DIM),
        ));
        lines.push(Line::default());
    }
    lines.extend(
        config_copy_status(app)
            .lines()
            .map(|line| Line::styled(line.to_owned(), palette.role(palette.muted, Modifier::DIM))),
    );
    Text::from(lines)
}

pub(crate) fn config_field(
    palette: &ThemePalette,
    label: &str,
    value: &str,
    style: Style,
) -> Vec<Line<'static>> {
    let mut lines = value.lines();
    let first = Line::from(vec![
        Span::styled(
            label.to_owned(),
            palette.role(palette.heading, Modifier::BOLD),
        ),
        Span::styled(lines.next().unwrap_or_default().to_owned(), style),
    ]);
    std::iter::once(first)
        .chain(lines.map(|line| Line::styled(line.to_owned(), style)))
        .collect()
}

fn config_variable_details(
    palette: &ThemePalette,
    detail: &yoctui_model::VariableDetail,
    compact: bool,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (label, value, color) in [
        (
            "Effective value: ",
            detail.effective_value.as_deref(),
            palette.syntax_value,
        ),
        (
            "Unexpanded value: ",
            detail.unexpanded_value.as_deref(),
            palette.syntax_value,
        ),
        (
            "Provenance: ",
            detail.provenance.as_deref(),
            palette.syntax_keyword,
        ),
    ] {
        let (value, style) = value.map_or_else(
            || ("unavailable", palette.role(palette.muted, Modifier::DIM)),
            |value| (value, palette.role(color, Modifier::empty())),
        );
        lines.extend(config_field(palette, label, value, style));
    }
    let overrides = if detail.active_overrides.is_empty() {
        "none reported".into()
    } else {
        detail.active_overrides.join(", ")
    };
    lines.extend(config_field(
        palette,
        "Active overrides: ",
        &overrides,
        palette.role(palette.syntax_operator, Modifier::ITALIC),
    ));
    let heading = Span::styled("Operations:", palette.role(palette.heading, Modifier::BOLD));
    if detail.operations.is_empty() {
        lines.push(Line::from(vec![
            heading,
            Span::styled(" none reported", palette.role(palette.muted, Modifier::DIM)),
        ]));
        return lines;
    }
    let mut prefix = if compact {
        vec![heading, Span::raw(" ")]
    } else {
        lines.push(Line::from(heading));
        vec![Span::raw("  ")]
    };
    for operation in &detail.operations {
        let source = operation.file.as_ref().map_or_else(
            || "source unavailable".into(),
            |file| {
                operation.line.map_or_else(
                    || file.display().to_string(),
                    |line| format!("{}:{line}", file.display()),
                )
            },
        );
        prefix.extend([
            Span::styled(
                operation.operation.clone(),
                palette.role(palette.syntax_operator, Modifier::BOLD),
            ),
            Span::raw(" @ "),
            Span::styled(
                source,
                palette.role(palette.syntax_keyword, Modifier::UNDERLINED),
            ),
        ]);
        if let Some(value) = &operation.value {
            prefix.push(Span::styled(
                " = ",
                palette.role(palette.syntax_operator, Modifier::BOLD),
            ));
            let mut value_lines = value.split('\n');
            let style = palette.role(palette.syntax_value, Modifier::empty());
            if let Some(first) = value_lines.next() {
                prefix.push(Span::styled(first.to_owned(), style));
            }
            lines.push(Line::from(std::mem::take(&mut prefix)));
            lines.extend(value_lines.map(|line| Line::styled(line.to_owned(), style)));
        } else {
            lines.push(Line::from(std::mem::take(&mut prefix)));
        }
        prefix.push(Span::raw("  "));
    }
    lines
}

fn config_copy_status(app: &App) -> String {
    let mut copy_disabled_reasons = Vec::new();
    let copy = [
        ("Alt+c effective", ConfigCopyValue::Effective),
        ("Alt+u unexpanded", ConfigCopyValue::Unexpanded),
    ]
    .into_iter()
    .map(|(label, value)| {
        selected_config_copy_value(app, value).map_or_else(
            |reason| {
                copy_disabled_reasons.push(format!("{label}: {reason}"));
                format!("{label}: disabled")
            },
            |_| format!("{label}: enabled"),
        )
    })
    .collect::<Vec<_>>()
    .join(" | ");
    let source = config_source_disabled_reason(app).map_or_else(
        || "o source: enabled".into(),
        |reason| format!("o source: disabled ({reason})"),
    );
    let scope = if app.workspace.recipes.is_empty() {
        "s scope: global only (no recipes reported)".into()
    } else {
        format!(
            "s scope: enabled ({} recipes; active {})",
            app.workspace.recipes.len(),
            app.config_scope.as_deref().unwrap_or("global")
        )
    };
    let compare = config_comparison(app).map_or_else(
        |reason| format!("c compare: disabled ({reason})"),
        |_| "c compare: enabled".into(),
    );
    let edit = if config_edit_disabled_reason(app).is_none() {
        "Alt+e edit: enabled"
    } else {
        "Alt+e edit: disabled"
    };
    let copy_disabled_reasons = if copy_disabled_reasons.is_empty() {
        String::new()
    } else {
        format!("\n{}", copy_disabled_reasons.join("\n"))
    };
    format!("{copy} | {edit}\n{scope}\n{compare}\n{source}{copy_disabled_reasons}")
}
