//! Config render.
use super::*;

pub(crate) fn config_variables(app: &App) -> Vec<(&String, &String)> {
    let mut variables = app.workspace.variables.iter().collect::<Vec<_>>();
    variables.sort_by_key(|(name, _)| *name);
    variables.retain(|(name, value)| {
        matches_metadata(&app.metadata_query, &[name.as_str(), value.as_str()])
    });
    variables
}

include!("config_render/details.rs");

fn config_action_summary(app: &App) -> Vec<Line<'static>> {
    let palette = ThemePalette::for_app(app);
    let key = palette.role(palette.informational, Modifier::BOLD);
    let control = |label, enabled| {
        [
            Span::styled(label, key),
            if enabled {
                Span::styled("enabled", palette.role(palette.success, Modifier::BOLD))
            } else {
                Span::styled("disabled", palette.role(palette.muted, Modifier::DIM))
            },
        ]
    };
    let scope = if app.workspace.recipes.is_empty() {
        "global only".into()
    } else {
        bounded_cell_text(app.config_scope.as_deref().unwrap_or("global"), 12)
    };
    let separator = Span::raw(" | ");
    [
        [
            control(
                "Alt+c effective: ",
                selected_config_copy_value(app, ConfigCopyValue::Effective).is_ok(),
            ),
            control(
                "Alt+u unexpanded: ",
                selected_config_copy_value(app, ConfigCopyValue::Unexpanded).is_ok(),
            ),
        ],
        [
            control("Alt+e edit: ", config_edit_disabled_reason(app).is_none()),
            control("c compare: ", config_comparison(app).is_ok()),
        ],
        [
            control("o source: ", config_source_disabled_reason(app).is_none()),
            [
                Span::styled("s scope: ", key),
                Span::styled(scope, palette.role(palette.syntax_keyword, Modifier::BOLD)),
            ],
        ],
    ]
    .into_iter()
    .map(|[left, right]| {
        Line::from(
            left.into_iter()
                .chain([separator.clone()])
                .chain(right)
                .collect::<Vec<_>>(),
        )
        .style(palette.title_strip())
    })
    .collect()
}

#[derive(Clone, Copy)]
enum ConfigDetailState<'a> {
    Unloaded,
    Loading,
    Failed(&'a str),
    Loaded(&'a yoctui_model::VariableDetail),
}

fn config_detail_state<'a>(app: &'a App, identity: &VariableIdentity) -> ConfigDetailState<'a> {
    if app.variable_detail_loading.contains(identity) {
        ConfigDetailState::Loading
    } else if let Some(error) = app.variable_detail_errors.get(identity) {
        ConfigDetailState::Failed(error)
    } else if let Some(detail) = app.variable_details.get(identity) {
        ConfigDetailState::Loaded(detail)
    } else {
        ConfigDetailState::Unloaded
    }
}

fn config_detail_state_style(palette: &ThemePalette, state: ConfigDetailState<'_>) -> Style {
    let tone = match state {
        ConfigDetailState::Unloaded => StatusTone::Muted,
        ConfigDetailState::Loading => StatusTone::Pending,
        ConfigDetailState::Failed(_) => StatusTone::Error,
        ConfigDetailState::Loaded(_) => StatusTone::Success,
    };
    status_tone_style(palette, tone)
}

fn config_detail_state_summary(
    app: &App,
    palette: &ThemePalette,
    selected: Option<(&String, &String)>,
    width: u16,
) -> Line<'static> {
    let Some((name, _)) = selected else {
        return Line::styled(
            "No selected configuration variable.",
            palette.role(palette.muted, Modifier::DIM),
        );
    };
    let identity = VariableIdentity {
        name: name.clone(),
        recipe: app.config_scope.clone(),
    };
    let state = config_detail_state(app, &identity);
    let text = match state {
        ConfigDetailState::Unloaded => "Detail not loaded; Enter inspect".into(),
        ConfigDetailState::Loading => "Loading authoritative detail…".into(),
        ConfigDetailState::Failed(error) => format!("Detail unavailable: {error}; Enter retry"),
        ConfigDetailState::Loaded(_) => format!("Variable: {name} · authoritative detail loaded"),
    };
    Line::styled(
        bounded_cell_text(&text, width),
        config_detail_state_style(palette, state),
    )
}

pub(crate) fn config(frame: &mut Frame, app: &App, area: Rect) {
    let palette = ThemePalette::for_app(app);
    let variables = config_variables(app);
    let variable_count = variables.len();
    let chunks = Layout::vertical([Constraint::Percentage(32), Constraint::Min(5)]).split(area);
    let list = Layout::vertical([Constraint::Length(1), Constraint::Min(3)]).split(chunks[0]);
    frame.render_widget(
        Paragraph::new(search_line(
            app,
            &app.metadata_query,
            app.metadata_searching,
            (variable_count > 0).then_some(app.config_selection),
            variable_count,
            SearchNavigation::Results,
            SearchExit::Done,
            list[0].width,
        ))
        .style(palette.title_strip()),
        list[0],
    );
    let capacity = usize::from(list[1].height.saturating_sub(3)).max(1);
    let viewport = yoctui_model::centered_viewport_range(
        (variable_count > 0).then_some(app.config_selection),
        variable_count,
        capacity,
    );
    let title = format!(
        "Effective configuration (shown: {} of {}, r refresh · Alt+e edit)",
        variable_count,
        app.workspace.variables.len()
    );
    let focused = pane_has_focus(app, FocusTarget::Workspace);
    let table_block = pane_block(app, &title, focused);
    let table_block = if focused {
        table_block
    } else {
        table_block.border_style(palette.role(palette.disabled, Modifier::empty()))
    };
    frame.render_widget(
        Table::new(
            variables[viewport.clone()]
                .iter()
                .enumerate()
                .map(|(index, (name, value))| {
                    let index = viewport.start + index;
                    Row::new([
                        Cell::from(name.as_str())
                            .style(palette.role(palette.syntax_name, Modifier::BOLD)),
                        Cell::from(value.as_str())
                            .style(palette.role(palette.syntax_value, Modifier::empty())),
                    ])
                    .style(selected_style(app, index == app.config_selection))
                }),
            [Constraint::Percentage(35), Constraint::Percentage(65)],
        )
        .header(
            Row::new(["Variable", "Effective value"])
                .style(palette.title_strip().add_modifier(Modifier::BOLD)),
        )
        .block(table_block),
        list[1],
    );
    let selected = variables.get(app.config_selection).copied();
    let mut detail = config_action_summary(app);
    detail.push(config_detail_state_summary(
        app,
        &palette,
        selected,
        chunks[1].width.saturating_sub(2),
    ));
    detail.extend(config_details(app, selected, true).lines);
    detail.extend([Line::default(), Line::styled(
        "r refreshes values; Enter refreshes detail; Alt+e edits local.conf; o opens provenance.",
        palette.role(palette.muted, Modifier::DIM),
    )]);
    frame.render_widget(
        Paragraph::new(detail)
            .block(
                pane_block(app, "Selected variable", false)
                    .border_style(palette.role(palette.disabled, Modifier::empty())),
            )
            .wrap(Wrap { trim: false }),
        chunks[1],
    );
}
pub(crate) fn bbmask(frame: &mut Frame, app: &App, area: Rect) {
    let palette = ThemePalette::for_app(app);
    let value = app.workspace.variables.get("BBMASK").map_or(
        "(BBMASK is not set in the effective configuration)",
        String::as_str,
    );
    let provenance = app
        .workspace
        .variable_provenance
        .get("BBMASK")
        .map_or("backend did not provide source provenance", String::as_str);
    let mut lines = vec![Line::styled(
        "Effective BBMASK patterns:",
        palette.role(palette.heading, Modifier::BOLD),
    )];
    lines.extend(
        value
            .split_whitespace()
            .enumerate()
            .map(|(index, pattern)| {
                Line::from(vec![
                    Span::styled(
                        format!("{:>3}. ", index + 1),
                        palette.role(palette.muted, Modifier::DIM),
                    ),
                    Span::styled(
                        pattern,
                        palette.role(palette.syntax_value, Modifier::empty()),
                    ),
                ])
            }),
    );
    if lines.len() == 1 {
        lines.push(Line::from("No masked recipe patterns are active."));
    }
    lines.push(Line::default());
    lines.extend(config_field(
        &palette,
        "Provenance: ",
        provenance,
        palette.role(palette.syntax_keyword, Modifier::UNDERLINED),
    ));
    lines.extend([Line::default(), Line::from("e edits the value; Yoctui previews the exact local.conf assignment and requires confirmation.")]);
    frame.render_widget(
        Paragraph::new(lines)
            .block(pane_block(
                app,
                "Effective BBMASK",
                pane_has_focus(app, FocusTarget::Workspace),
            ))
            .wrap(Wrap { trim: false }),
        area,
    );
}
