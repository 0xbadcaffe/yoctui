//! Raw dialog.
use super::*;

pub(crate) fn indexed_arguments(arguments: &[String]) -> String {
    arguments
        .iter()
        .enumerate()
        .map(|(index, argument)| format!("[{index}] {argument}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn raw_form_selector_text(
    app: &App,
    command: &yoctui_model::RawCommand,
    parameter: &yoctui_model::RawParameter,
) -> String {
    match yoctui_app::raw_form_parameter_selector(app, command, &parameter.id) {
        Ok(selector) => match selector.inventory {
            yoctui_model::RawSelectorInventory::Available { choices } => format!(
                "Selector: {} choice{} (authoritative){}",
                choices.len(),
                if choices.len() == 1 { "" } else { "s" },
                if selector.manual_entry {
                    " · manual allowed"
                } else {
                    ""
                }
            ),
            yoctui_model::RawSelectorInventory::Unavailable { reason } => format!(
                "Selector unavailable: {reason}{}",
                if selector.manual_entry {
                    " · manual entry allowed"
                } else {
                    ""
                }
            ),
        },
        Err(yoctui_model::RawSelectorError::NotInventoryBacked { .. }) => {
            "Selector: manual entry".into()
        }
        Err(error) => format!("Selector unavailable: {error}"),
    }
}

pub(crate) fn raw_command_form_dialog(
    frame: &mut Frame,
    app: &App,
    form: &yoctui_model::RawCommandForm,
    area: Rect,
) {
    let popup = dialog_popup_rect(area, 110, 30);
    clear_popup(frame, app, popup);
    let block = dialog_block(app, "Run BitBake Command", DialogTone::Standard);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.is_empty() {
        return;
    }
    let catalog = yoctui_model::builtin_raw_catalog();
    let Some(command) = catalog.command(&form.command) else {
        frame.render_widget(
            Paragraph::new("The Raw form command is stale.\n\nq/Esc closes without execution.")
                .wrap(Wrap { trim: false }),
            inner,
        );
        return;
    };
    let sections = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(4),
        Constraint::Length(3),
    ])
    .split(inner);
    frame.render_widget(
        Paragraph::new(format!(
            "Template: {}\nCatalog: {} · Capability generation: {}\nBuild directory: {}",
            raw_command_template(command),
            catalog.version,
            form.capability_generation,
            form.build_directory.display()
        ))
        .wrap(Wrap { trim: false }),
        sections[0],
    );

    let total_fields = form.field_order.len().saturating_add(1);
    let field_rows = 2usize;
    let visible = usize::from(sections[1].height) / field_rows;
    let viewport = yoctui_model::centered_viewport_range(
        Some(form.field_selection.min(total_fields.saturating_sub(1))),
        total_fields,
        visible.max(1),
    );
    let position =
        BoundedScrollIndicator::new(viewport.start, viewport.len(), total_fields).label();
    let palette = ThemePalette::for_app(app);
    let mut lines = Vec::new();
    for index in viewport {
        let selected = index == form.field_selection;
        let marker = if selected { "▶" } else { " " };
        if let Some(parameter_id) = form.field_order.get(index) {
            let Some(parameter) = command
                .parameters
                .iter()
                .find(|parameter| &parameter.id == parameter_id)
            else {
                lines.push(Line::from(format!(
                    "{marker} Stale parameter: {parameter_id}"
                )));
                lines.push(Line::from("  The catalog definition is unavailable."));
                continue;
            };
            let Some(field) = form.fields.get(parameter_id) else {
                lines.push(Line::from(format!("{marker} {}", parameter.label)));
                lines.push(Line::from("  Form state unavailable."));
                continue;
            };
            let value = if field.editor.text.is_empty() {
                match parameter.presence {
                    yoctui_model::RawParameterPresence::Required => "<required>",
                    yoctui_model::RawParameterPresence::Optional => "<optional>",
                }
            } else {
                &field.editor.text
            };
            let mode = if field.editor.editing {
                "INSERT"
            } else {
                "NORMAL"
            };
            let search_hint = if parameter.kind == yoctui_model::RawParameterKind::Recipe
                && !field.editor.editing
            {
                " · / search recipes"
            } else {
                ""
            };
            lines.push(Line::styled(
                bounded_cell_text(
                    &format!(
                        "{marker} {} {} · {} · {} · {mode}{search_hint}",
                        parameter.label,
                        parameter.placeholder,
                        raw_parameter_kind_label(parameter.kind),
                        raw_parameter_presence_label(parameter.presence)
                    ),
                    sections[1].width,
                ),
                if selected {
                    palette.selected()
                } else {
                    palette.base()
                },
            ));
            let detail = field.validation_error.as_ref().map_or_else(
                || {
                    format!(
                        "  Value: {value} · {}",
                        raw_form_selector_text(app, command, parameter)
                    )
                },
                |error| format!("  ERROR: {error} · Value: {value}"),
            );
            lines.push(Line::styled(
                bounded_cell_text(&detail, sections[1].width),
                field.validation_error.as_ref().map_or_else(
                    || palette.base(),
                    |_| palette.role(palette.error, Modifier::BOLD),
                ),
            ));
        } else {
            let editor = &form.additional_arguments;
            let value = if editor.editor.text.is_empty() {
                "<none>"
            } else {
                &editor.editor.text
            };
            let mode = if editor.editor.editing {
                "INSERT"
            } else {
                "NORMAL"
            };
            lines.push(Line::styled(
                format!("{marker} Additional arguments · {mode}"),
                if selected {
                    palette.selected()
                } else {
                    palette.base()
                },
            ));
            let detail = editor.validation_error.as_ref().map_or_else(
                || format!("  Value: {value} · native argv only; no shell evaluation"),
                |error| format!("  ERROR: {error} · Value: {value}"),
            );
            lines.push(Line::styled(
                bounded_cell_text(&detail, sections[1].width),
                editor.validation_error.as_ref().map_or_else(
                    || palette.base(),
                    |_| palette.role(palette.error, Modifier::BOLD),
                ),
            ));
        }
    }
    frame.render_widget(
        Paragraph::new(lines).block(Block::default().title(format!("Fields · {position}"))),
        sections[1],
    );
    let editing = form
        .field_order
        .get(form.field_selection)
        .and_then(|parameter| form.fields.get(parameter))
        .map_or(form.additional_arguments.editor.editing, |field| {
            field.editor.editing
        });
    let hints = if editing {
        "INSERT · ←/→ cursor · Ctrl+C copy · Ctrl+V paste · Esc Normal\nEnter validates and opens exact preview · Tab/Shift+Tab field"
    } else {
        "NORMAL · i edit · e replace · ←/→ choose · Ctrl+C copy · Ctrl+V paste\nEnter validates and opens exact preview · Tab field · Esc close"
    };
    frame.render_widget(
        Paragraph::new(if let Some(message) = &app.raw_mode.notification {
            format!("{}\n{hints}", bounded_cell_text(message, sections[2].width))
        } else {
            hints.to_owned()
        })
        .wrap(Wrap { trim: false }),
        sections[2],
    );
}

pub(crate) fn raw_recipe_picker_dialog(
    frame: &mut Frame,
    app: &App,
    picker: &yoctui_model::RawRecipePicker,
    area: Rect,
) {
    let popup = dialog_popup_rect(area, 78, 24);
    clear_popup(frame, app, popup);
    let block = dialog_block(app, "Choose recipe", DialogTone::Standard);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if inner.is_empty() {
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .split(inner);
    frame.render_widget(
        Paragraph::new(format!(
            "{}\nType or paste to filter · Ctrl+U clear",
            bounded_cell_text(&format!("Search recipes: {}", picker.query), rows[0].width)
        )),
        rows[0],
    );
    let filtered = picker.filtered();
    let viewport_height = usize::from(rows[1].height).max(1);
    let viewport = yoctui_model::centered_viewport_range(
        (!filtered.is_empty()).then_some(picker.selection.min(filtered.len().saturating_sub(1))),
        filtered.len(),
        viewport_height,
    );
    let palette = ThemePalette::for_app(app);
    let lines = filtered[viewport.clone()]
        .iter()
        .enumerate()
        .map(|(offset, recipe)| {
            let index = viewport.start + offset;
            Line::styled(
                bounded_cell_text(
                    &format!(
                        "{} {}",
                        if index == picker.selection {
                            "▶"
                        } else {
                            " "
                        },
                        recipe
                    ),
                    rows[1].width,
                ),
                if index == picker.selection {
                    palette.selected()
                } else {
                    palette.base()
                },
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(if lines.is_empty() {
            vec![Line::raw("No recipes match the search.")]
        } else {
            lines
        })
        .block(Block::default().title(format!(
            "Recipes · {}",
            BoundedScrollIndicator::new(viewport.start, viewport.len(), filtered.len()).label()
        ))),
        rows[1],
    );
    let mut hints = vec![Line::raw(
        "↑/↓ select · Enter use recipe · Ctrl+C copy · Esc back",
    )];
    if let Some(message) = &app.raw_mode.notification {
        hints.push(Line::raw(bounded_cell_text(message, rows[2].width)));
    }
    frame.render_widget(Paragraph::new(hints), rows[2]);
}

pub fn render_raw_execution_preview(
    frame: &mut Frame,
    preview: &yoctui_model::RawExecutionPreview,
    area: Rect,
) {
    render_raw_execution_preview_at(frame, preview, area, 0, None);
}

pub(crate) fn render_raw_execution_preview_at(
    frame: &mut Frame,
    preview: &yoctui_model::RawExecutionPreview,
    area: Rect,
    scroll: usize,
    notification: Option<&str>,
) {
    if area.is_empty() {
        return;
    }
    let block = Block::default()
        .title("Run BitBake Command")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }

    let implementations = if preview.implementations.is_empty() {
        "none".into()
    } else {
        preview
            .implementations
            .iter()
            .map(|(capability, implementation)| format!("{}={implementation}", capability.as_str()))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut lines = vec![
        Line::from(format!("Command: {}", preview.command)),
        Line::from(format!(
            "Catalog: {}  Capability generation: {}",
            preview.catalog_version, preview.capability_generation
        )),
        Line::from(format!(
            "Build directory: {}",
            preview.build_directory.display()
        )),
        Line::from(format!(
            "Interaction: {:?}  Safety: {:?}",
            preview.interaction, preview.safety
        )),
        Line::from(format!("Implementations: {implementations}")),
    ];
    if preview.capability_issues.is_empty() {
        lines.push(Line::from("Capability limitations: none"));
    } else {
        lines.push(Line::from("Capability limitations:"));
        for issue in &preview.capability_issues {
            lines.push(Line::from(format!("- {}", issue.reason)));
            lines.extend(
                issue
                    .limitations
                    .iter()
                    .map(|limitation| Line::from(format!("  - {limitation}"))),
            );
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from("Exact indexed native argv:"));
    lines.extend(preview.indexed_arguments.iter().map(|argument| {
        let source = match argument.source {
            yoctui_model::RawPreviewArgumentSource::Executable => "executable".into(),
            yoctui_model::RawPreviewArgumentSource::Template { index } => {
                format!("template {index}")
            }
            yoctui_model::RawPreviewArgumentSource::Additional { index } => {
                format!("additional {index}")
            }
        };
        let value = if argument.value.is_empty() {
            "EMPTY".into()
        } else {
            argument.value.clone()
        };
        Line::from(format!("[{}] {value}  ({source})", argument.index))
    }));
    let visual = raw_preview_visual_lines(lines, inner.width);
    let sections = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(inner);
    let start = scroll.min(visual.len().saturating_sub(usize::from(sections[0].height)));
    let hint = notification.map(str::to_owned).unwrap_or_else(|| {
        format!(
            "PgUp/PgDn review {}/{} · Enter run · Esc edit",
            start + 1,
            visual.len()
        )
    });
    frame.render_widget(
        Paragraph::new(
            visual
                .into_iter()
                .skip(start)
                .take(usize::from(sections[0].height))
                .collect::<Vec<_>>(),
        ),
        sections[0],
    );
    frame.render_widget(
        Paragraph::new(bounded_cell_text(&hint, sections[1].width)),
        sections[1],
    );
}

fn raw_preview_visual_lines(lines: Vec<Line<'_>>, columns: u16) -> Vec<Line<'static>> {
    let mut output = Vec::new();
    for line in lines {
        let mut row = String::new();
        let mut width = 0;
        for character in line.spans.iter().flat_map(|span| span.content.chars()) {
            if character == '\n' {
                output.push(Line::from(std::mem::take(&mut row)));
                width = 0;
                continue;
            }
            let symbol = if character.is_control() {
                character.escape_default().to_string()
            } else {
                character.to_string()
            };
            let symbol_width = Line::from(symbol.as_str()).width();
            if width + symbol_width > usize::from(columns) && !row.is_empty() {
                output.push(Line::from(std::mem::take(&mut row)));
                width = 0;
            }
            row.push_str(&symbol);
            width += symbol_width;
        }
        output.push(Line::from(row));
    }
    output
}
