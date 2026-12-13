//! Persistent hardware-document library, browser, and embedded viewer.

use super::*;
use ratatui::layout::Margin;
use yoctui_model::{HardwareDocumentKind, HardwareOcr, HardwarePresentation, HardwarePreview};

pub(super) fn hardware_workspace(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(viewer) = app.hardware.viewer.as_ref() {
        render_viewer(frame, app, area, viewer);
    } else if app.hardware.projects.visible {
        hardware_projects_render::render(frame, app, area);
    } else if let Some(browser) = app.hardware.browser.as_ref() {
        render_browser(frame, app, area, browser);
    } else {
        render_library(frame, app, area);
    }
    if let Some(document) = app.hardware.removal_pending.as_ref() {
        render_remove_confirmation(frame, app, area, document);
    }
}

fn render_library(frame: &mut Frame, app: &App, area: Rect) {
    let palette = ThemePalette::for_app(app);
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .split(area);
    let categories = HardwareCategory::ALL
        .iter()
        .map(|category| {
            Span::styled(
                format!(" {} ", category.label()),
                if *category == app.hardware.category {
                    palette.selected().add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(palette.secondary_foreground)
                },
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(Line::from(categories)).block(
            pane_frame(app, false)
                .title(" Hardware · document library ")
                .border_style(Style::default().fg(palette.focused_border)),
        ),
        rows[0],
    );

    let documents = app.hardware.visible_documents();
    let capacity = usize::from(rows[1].height.saturating_sub(2)).max(1);
    let viewport = yoctui_model::centered_viewport_range(
        (!documents.is_empty()).then_some(app.hardware.selection),
        documents.len(),
        capacity,
    );
    let lines = if documents.is_empty() {
        vec![Line::from(
            "No documents in this category. Press a to browse and add one.",
        )]
    } else {
        documents[viewport.clone()]
            .iter()
            .enumerate()
            .map(|(offset, document)| {
                let selected = offset + viewport.start == app.hardware.selection;
                Line::from(vec![
                    Span::styled(
                        if selected { "▶ " } else { "  " },
                        Style::default().fg(palette.accent),
                    ),
                    Span::styled(
                        format!(
                            "{:<18}",
                            if app.hardware.document_is_missing(document) {
                                "Missing"
                            } else {
                                document.kind.label()
                            }
                        ),
                        Style::default().fg(palette.informational),
                    ),
                    Span::styled(
                        document.name(),
                        if selected {
                            palette.selected()
                        } else {
                            Style::default()
                        },
                    ),
                ])
            })
            .collect()
    };
    frame.render_widget(
        Paragraph::new(lines).block(
            pane_frame(app, false)
                .title(format!(
                    " {} · {} document{} ",
                    app.hardware.category.label(),
                    documents.len(),
                    if documents.len() == 1 { "" } else { "s" }
                ))
                .border_style(Style::default().fg(palette.inactive_border)),
        ),
        rows[1],
    );
    let detail = app.hardware.selected_document().map_or_else(
        || "Supported: PDF, KiCad .kicad_sch/.sch, SVG, PNG, JPEG, GIF, BMP, TIFF, WebP".into(),
        |document| document.path.display().to_string(),
    );
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(detail),
            Line::from("←/→ category  ↑/↓ select  Enter view  e edit text  a add  d remove  r reload  p Projects  F12 menu"),
        ])
        .style(Style::default().fg(palette.secondary_foreground)),
        rows[2],
    );
}

fn render_browser(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    browser: &yoctui_model::HardwareBrowserState,
) {
    let palette = ThemePalette::for_app(app);
    let rows = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(3),
        Constraint::Length(2),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new(format!(
            "Directory: {}\nAdd to: {}   ←/→ changes category",
            browser.directory.display(),
            browser.category.label()
        ))
        .block(
            pane_frame(app, false)
                .title(" Add hardware document ")
                .border_style(Style::default().fg(palette.focused_border)),
        ),
        rows[0],
    );
    let capacity = usize::from(rows[1].height.saturating_sub(2)).max(1);
    let viewport = yoctui_model::centered_viewport_range(
        (!browser.entries.is_empty()).then_some(browser.selection),
        browser.entries.len(),
        capacity,
    );
    let mut lines = browser.entries[viewport.clone()]
        .iter()
        .enumerate()
        .map(|(offset, entry)| {
            let selected = offset + viewport.start == browser.selection;
            let kind = if entry.is_directory {
                "DIR"
            } else {
                entry.kind.map_or("?", |kind| kind.label())
            };
            Line::from(vec![
                Span::styled(
                    format!("{kind:<18}"),
                    Style::default().fg(palette.informational),
                ),
                Span::styled(
                    entry.name.clone(),
                    if selected {
                        palette.selected()
                    } else {
                        Style::default()
                    },
                ),
            ])
        })
        .collect::<Vec<_>>();
    if browser.loading {
        lines.insert(
            0,
            Line::styled(
                "⠋ Loading directory…",
                palette.role(palette.running, Modifier::BOLD),
            ),
        );
    } else if let Some(error) = browser.error.as_ref() {
        lines.insert(
            0,
            Line::styled(error, palette.role(palette.error, Modifier::BOLD)),
        );
    } else if lines.is_empty() {
        lines.push(Line::from("No supported documents or directories."));
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            pane_frame(app, false)
                .title(" Files ")
                .border_style(Style::default().fg(palette.inactive_border)),
        ),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new("Enter open/add  Backspace parent  ←/→ category  a add file  Esc cancel")
            .style(Style::default().fg(palette.secondary_foreground)),
        rows[2],
    );
}

fn render_viewer(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    viewer: &yoctui_model::HardwareViewerState,
) {
    let palette = ThemePalette::for_app(app);
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(2),
        Constraint::Length(2),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new(viewer_title(app, viewer, rows[0].width))
            .block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(Style::default().fg(palette.focused_border)),
            )
            .style(palette.role(palette.heading, Modifier::BOLD)),
        rows[0],
    );
    if viewer.loading {
        frame.render_widget(
            Paragraph::new("⠋ Loading hardware document…")
                .style(palette.role(palette.running, Modifier::BOLD)),
            rows[1],
        );
    } else if let Some(error) = viewer.error.as_ref() {
        frame.render_widget(
            Paragraph::new(error.as_str())
                .wrap(Wrap { trim: false })
                .style(palette.role(palette.error, Modifier::BOLD)),
            rows[1],
        );
    } else if viewer.presentation == yoctui_model::HardwarePresentation::Text
        && !viewer.searchable_text.is_empty()
    {
        render_text_preview(frame, app, rows[1], viewer, &viewer.searchable_text, None);
    } else if let Some(preview) = viewer.preview.as_ref() {
        match preview {
            yoctui_model::HardwarePreview::Source(content) => {
                frame.render_widget(
                    Paragraph::new(source_preview(content, &viewer.document.name(), app))
                        .scroll((viewer.pan_y.min(u16::MAX as usize) as u16, 0)),
                    rows[1],
                );
            }
            yoctui_model::HardwarePreview::Text { lines, limitation } => {
                render_text_preview(frame, app, rows[1], viewer, lines, limitation.as_deref())
            }
            yoctui_model::HardwarePreview::Raster(raster) => {
                if app.hardware.graphics_capability
                    != yoctui_model::HardwareGraphicsCapability::Sixel
                {
                    hardware_raster_render::render_raster_preview(
                        frame,
                        rows[1],
                        viewer,
                        raster,
                        app.hardware.graphics_capability
                            == yoctui_model::HardwareGraphicsCapability::Octants,
                    );
                }
            }
        }
    }
    let search = if viewer.searching {
        format!("Tab Navigator · Search: {}_", viewer.query)
    } else if viewer.query.is_empty() {
        match viewer.pdf.ocr {
            HardwareOcr::Reading => "Reading text locally… · PgUp/PgDn pages · Esc library".into(),
            HardwareOcr::Missing => "Install tesseract-ocr for scanned text · o desktop PDF · Esc library".into(),
            HardwareOcr::Failed => "OCR failed · r retry · o desktop PDF · Esc library".into(),
            HardwareOcr::NoText => "No additional text recognized · +/- zoom · o desktop PDF · Esc library".into(),
            _ if is_pdf_reader(viewer) => "/ find · Ctrl+C copy · ↑↓ scroll · Esc library · Tab Navigator".into(),
            _ if viewer.document.kind == HardwareDocumentKind::Pdf => "/ find · Ctrl+C copy text · Ctrl+wheel zoom · drag/arrows pan · Esc library".into(),
            _ => "Esc library · Tab Navigator · / find · v page/text · Ctrl+C copy text · Ctrl+wheel zoom · drag/arrows pan".into(),
        }
    } else {
        format!(
            "Tab Navigator · Search: {} · {}/{}",
            viewer.query,
            viewer
                .match_selection
                .saturating_add(1)
                .min(viewer.matches.len()),
            viewer.matches.len()
        )
    };
    let mut hints = Line::default();
    if let Some(button) = yoctui_app::hardware_pdf_toggle(viewer) {
        hints.push_span(Span::styled(
            button,
            palette.role(palette.heading, Modifier::BOLD),
        ));
        hints.push_span(" ");
    }
    hints.push_span(Span::styled(search, Style::default().fg(palette.accent)));
    frame.render_widget(
        Paragraph::new(vec![Line::from(yoctui_app::HARDWARE_VIEWER_TOOLBAR), hints]),
        rows[2],
    );
}

fn is_pdf_reader(viewer: &yoctui_model::HardwareViewerState) -> bool {
    viewer.document.kind == HardwareDocumentKind::Pdf
        && viewer.presentation == HardwarePresentation::Text
        && matches!(viewer.preview, Some(HardwarePreview::Raster(_)))
}

fn viewer_title(app: &App, viewer: &yoctui_model::HardwareViewerState, width: u16) -> String {
    let mut mode = presentation_label(app, viewer).to_owned();
    if !is_pdf_reader(viewer) {
        let fit = if viewer.fit_width { "width" } else { "zoom" };
        mode = format!("{fit} {}% · {mode}", viewer.zoom_percent);
    }
    if viewer.pdf.ocr == HardwareOcr::Recognized {
        mode.push_str(" · OCR");
    }
    let export = if matches!(
        viewer.document.kind,
        HardwareDocumentKind::Altium | HardwareDocumentKind::Expedition
    ) && matches!(viewer.preview, Some(HardwarePreview::Raster(_)))
    {
        " · PDF export"
    } else {
        ""
    };
    let info = format!(
        "{}{} · page {}/{} · {mode}",
        viewer.document.kind.label(),
        export,
        viewer.page,
        viewer.page_count
    );
    let name = viewer.document.name();
    let title = format!("{name} · {info}");
    if viewer.document.kind == HardwareDocumentKind::Pdf
        && Line::from(title.as_str()).width() > usize::from(width)
    {
        format!("{info} · {name}")
    } else {
        title
    }
}

fn presentation_label(app: &App, viewer: &yoctui_model::HardwareViewerState) -> &'static str {
    match viewer.presentation {
        yoctui_model::HardwarePresentation::Text => "Text",
        yoctui_model::HardwarePresentation::Page
            if app.hardware.graphics_capability
                == yoctui_model::HardwareGraphicsCapability::Sixel
                && matches!(
                    viewer.preview,
                    Some(yoctui_model::HardwarePreview::Raster(_))
                ) =>
        {
            "Native page"
        }
        yoctui_model::HardwarePresentation::Page
            if matches!(
                viewer.preview,
                Some(yoctui_model::HardwarePreview::Raster(_))
            ) =>
        {
            "Terminal page"
        }
        yoctui_model::HardwarePresentation::Page
            if matches!(
                viewer.document.kind,
                HardwareDocumentKind::Altium | HardwareDocumentKind::Expedition
            ) =>
        {
            "Source only"
        }
        yoctui_model::HardwarePresentation::Page => "Terminal preview",
    }
}

fn render_text_preview(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    viewer: &yoctui_model::HardwareViewerState,
    lines: &[String],
    limitation: Option<&str>,
) {
    let palette = ThemePalette::for_app(app);
    let reader = is_pdf_reader(viewer);
    let area = if reader {
        area.inner(Margin {
            horizontal: (area.width.saturating_sub(116) / 2).max(1),
            vertical: u16::from(area.height >= 20),
        })
    } else {
        area
    };
    let capacity = usize::from(area.height).saturating_sub(usize::from(limitation.is_some()));
    let mut visible = lines
        .iter()
        .skip(viewer.pan_y)
        .take(capacity)
        .enumerate()
        .map(|(offset, line)| {
            let text = line.chars().skip(viewer.pan_x).collect::<String>();
            let index = viewer.pan_y + offset;
            let matched = viewer.matches.binary_search(&index).is_ok();
            let heading = reader
                && !text.is_empty()
                && text.len() <= 48
                && lines
                    .get(index + 1)
                    .is_some_and(|next| next.trim().is_empty());
            Line::styled(
                text,
                if matched {
                    palette.role(palette.warning, Modifier::BOLD)
                } else if heading {
                    palette.role(palette.accent, Modifier::BOLD)
                } else {
                    Style::default().fg(palette.primary_foreground)
                },
            )
        })
        .collect::<Vec<_>>();
    if let Some(limitation) = limitation {
        visible.insert(
            0,
            Line::styled(limitation, Style::default().fg(palette.warning)),
        );
    }
    frame.render_widget(Paragraph::new(visible).wrap(Wrap { trim: false }), area);
}

fn render_remove_confirmation(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    document: &yoctui_model::HardwareDocument,
) {
    let palette = ThemePalette::for_app(app);
    let popup = bounded_dialog_rect(area, 72, 7);
    frame.render_widget(Clear, popup);
    frame.render_widget(Paragraph::new(format!("Remove {} from the Hardware library?\n\nEnter/y confirm   Esc/n cancel\nThe source file will not be deleted.", document.name()))
        .wrap(Wrap { trim: false }).block(pane_frame(app, false)
        .title(" Confirm removal ").border_style(Style::default().fg(palette.warning))), popup);
}
