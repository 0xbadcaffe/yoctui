use super::*;
use yoctui_model::{OperationOutcome, OperationProgress};

pub fn status_width(app: &App, width: u16) -> u16 {
    if app.operation_display.active.is_empty() && app.operation_display.recent.is_empty() {
        0
    } else if app.operation_display.active.is_empty() {
        16
    } else {
        (width / 2).clamp(34, 68)
    }
}

pub(crate) fn status(frame: &mut Frame, app: &App, area: Rect, palette: &ThemePalette) {
    let Some(operation) = app.operation_display.foreground(app.screen) else {
        frame.render_widget(
            Paragraph::new("F10 Operations")
                .right_aligned()
                .style(palette.surface()),
            area,
        );
        return;
    };
    let more = app.operation_display.active.len().saturating_sub(1);
    let extra = if more == 0 {
        " F10".into()
    } else {
        format!(" +{more} F10")
    };
    frame.render_widget(
        progress_line(app, operation, &extra, area.width, palette),
        area,
    );
}

pub(crate) fn progress_line(
    app: &App,
    operation: &OperationProgress,
    suffix: &str,
    width: u16,
    palette: &ThemePalette,
) -> Line<'static> {
    const BAR_WIDTH: usize = 8;
    let detail = match operation.units {
        Some((done, total)) => format!("{done}/{total}"),
        None => "Working".into(),
    };
    let label = if width >= 54 && operation.stage != "Working" {
        format!("{} · {}", operation.label, operation.stage)
    } else {
        operation.label.clone()
    };
    let tail = format!(" {detail}{suffix}");
    let width_left = usize::from(width).saturating_sub(BAR_WIDTH + 4 + tail.len());
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(
            crate::widgets::bounded_cell_text(&label, width_left as u16),
            palette.role(palette.primary_foreground, Modifier::BOLD),
        ),
        Span::raw(" ["),
    ];
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let track = Style::default().fg(palette.inactive_border);
    let active = Style::default().fg(palette.accent);
    if let Some((done, total)) = operation.units {
        spans.extend(crate::level_bar::level_bar(
            BAR_WIDTH as u16,
            done,
            total,
            unicode,
            active,
            track,
        ));
    } else {
        const PULSE: usize = 3;
        let frame = if app.reduced_motion {
            0
        } else {
            app.animation_frame
        };
        let position = (frame % (BAR_WIDTH - PULSE + 1) as u64) as usize;
        let empty = crate::level_bar::empty(unicode);
        spans.push(Span::styled(empty.repeat(position), track));
        spans.push(Span::styled(if unicode { "▓█▓" } else { "###" }, active));
        spans.push(Span::styled(
            empty.repeat(BAR_WIDTH - position - PULSE),
            track,
        ));
    }
    spans.extend([
        Span::raw("]"),
        Span::styled(tail, Style::default().fg(palette.accent)),
    ]);
    Line::from(spans)
}

pub(crate) fn notice(frame: &mut Frame, app: &App, area: Rect) {
    let Some(notice) = &app.operation_display.notice else {
        return;
    };
    let (title, tone, detail) = presentation(&notice.outcome);
    let width = area.width.saturating_sub(4).min(64);
    let popup = Rect::new(area.right() - width - 1, area.y, width, area.height);
    let body = if let Some(detail) = detail {
        let detail = detail.lines().next().unwrap_or_default();
        format!("{} · {detail}", notice.label)
    } else {
        notice.label.clone()
    };
    if area.height == 1 {
        let palette = ThemePalette::for_app(app);
        let color = match tone {
            DialogTone::Error => palette.error,
            _ => palette.informational,
        };
        let text = format!("{title} · {body}");
        frame.render_widget(
            Line::styled(
                crate::widgets::bounded_cell_text(&text, area.width),
                palette.role(color, Modifier::BOLD),
            ),
            area,
        );
        return;
    }
    frame.render_widget(
        Paragraph::new(crate::widgets::bounded_cell_text(&body, width - 2))
            .block(dialog_block(app, title, tone)),
        popup,
    );
}

fn presentation(outcome: &OperationOutcome) -> (&'static str, DialogTone, Option<&str>) {
    match outcome {
        OperationOutcome::Succeeded => ("Operation completed", DialogTone::Standard, None),
        OperationOutcome::Partial(detail) => (
            "Operation completed with limitations",
            DialogTone::Standard,
            Some(detail),
        ),
        OperationOutcome::Failed(detail) => ("Operation failed", DialogTone::Error, Some(detail)),
        OperationOutcome::Cancelled => ("Operation cancelled", DialogTone::Standard, None),
    }
}

pub(crate) fn operations(frame: &mut Frame, app: &App, area: Rect) {
    let popup = bounded_dialog_rect(
        area,
        area.width.saturating_sub(8).min(110),
        area.height.saturating_sub(5),
    );
    let block = dialog_block(app, "Operations", DialogTone::Standard);
    let inner = block.inner(popup);
    clear_popup(frame, app, popup);
    frame.render_widget(block, popup);
    let palette = ThemePalette::for_app(app);
    let display = &app.operation_display;
    frame.render_widget(
        Line::from(format!(
            "{} running · {} recent · ↑/↓ scroll · Esc close",
            display.active.len(),
            display.recent.len()
        )),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let visible = usize::from(inner.height.saturating_sub(1));
    let offset = display
        .scroll
        .min((display.active.len() + display.recent.len()).saturating_sub(visible));
    let active = display
        .active
        .iter()
        .map(|operation| progress_line(app, operation, "", inner.width, &palette));
    let recent = display.recent.iter().map(|result| {
        let (title, _, detail) = presentation(&result.outcome);
        // Completion details may include external tool output. Keep it on one row.
        let detail = detail
            .and_then(|detail| detail.lines().next())
            .unwrap_or_default();
        let text = if detail.is_empty() {
            format!(" {} · {title}", result.label)
        } else {
            format!(" {} · {title} · {detail}", result.label)
        };
        Line::from(crate::widgets::bounded_cell_text(&text, inner.width))
    });
    let rows = active
        .chain(recent)
        .skip(offset)
        .take(visible)
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(rows),
        Rect::new(
            inner.x,
            inner.y + 1,
            inner.width,
            inner.height.saturating_sub(1),
        ),
    );
}
