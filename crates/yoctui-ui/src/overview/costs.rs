use super::*;
use yoctui_model::{CostMetric, TaskCost};

fn time(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else if ms < 60000 {
        format!("{:.2}s", ms as f64 / 1000.)
    } else {
        format!("{}m{:02}s", ms / 60000, ms / 1000 % 60)
    }
}

fn reading(metric: CostMetric, row: &TaskCost) -> String {
    match metric {
        CostMetric::Time => time(row.elapsed_ms),
        CostMetric::PeakMemory => row
            .peak_kib
            .map_or_else(|| "--".into(), |n| format_bytes(n.saturating_mul(1024))),
        CostMetric::DiskIo => row.io_bytes.map_or_else(|| "--".into(), format_bytes),
    }
}

pub(super) fn render(frame: &mut Frame, app: &App, area: Rect, timeline: bool) {
    let state = &app.build_stats;
    let palette = ThemePalette::for_app(app);
    let Some(report) = &state.report else {
        let msg = state.error.as_deref().unwrap_or(if state.loading {
            "Reading retained task timings…"
        } else {
            "Open a build directory with buildstats enabled."
        });
        empty_insight(
            frame,
            area,
            "Build costs",
            &format!("{msg}\n9 Build costs · r Refresh"),
        );
        return;
    };
    let stamp = report
        .runs
        .get(report.current)
        .map_or("unknown", String::as_str);
    let title = if timeline {
        "Retained timeline"
    } else {
        "Build costs"
    };
    let block = pane_frame(app, false).title(format!(" {title} · {stamp} · buildstats "));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let area = inner;
    let [summary, keys, rows, detail] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .areas(area);
    let heading = palette.role(palette.heading, Modifier::BOLD);
    let muted = palette.role(palette.muted, Modifier::empty());
    let accent = palette.role(palette.accent, Modifier::BOLD);
    let metric = state.metric;
    let name = match metric {
        CostMetric::Time => "Duration",
        CostMetric::PeakMemory => "Peak RSS",
        CostMetric::DiskIo => "Disk I/O",
    };
    let wall = report.wall_time_ms.map_or_else(|| "--".into(), time);
    let unit = if report.tasks.len() == 1 {
        "task"
    } else {
        "tasks"
    };
    let mut status = format!(
        "{} {unit}  Wall {wall}  Run {}/{}",
        report.tasks.len(),
        report.current + 1,
        report.runs.len()
    );
    if report.skipped != 0 {
        status.push_str(&format!("  {} incomplete", report.skipped))
    }
    if report.truncated {
        status.push_str("  partial")
    }
    if state.loading {
        status.push_str("  Loading…")
    }
    frame.render_widget(Paragraph::new(Line::styled(status, heading)), summary);
    if timeline {
        frame.render_widget(
            Paragraph::new(Line::styled(
                "Recorded starts and durations · 9 Rank tasks / change run",
                accent,
            )),
            keys,
        );
        let Some(start) = state
            .timeline
            .first()
            .and_then(|&i| report.tasks[i].started_ms)
        else {
            frame.render_widget(
                Paragraph::new("No recorded start times. Press 9 for task durations."),
                rows,
            );
            return;
        };
        let duration = state.end_ms.saturating_sub(start).max(1);
        let width = usize::from(rows.width.saturating_sub(39));
        let lines = state
            .timeline
            .iter()
            .take(usize::from(rows.height))
            .map(|&i| {
                let t = &report.tasks[i];
                let offset = t.started_ms.unwrap_or(start).saturating_sub(start);
                let from = (u128::from(offset) * width as u128 / u128::from(duration)) as usize;
                let size = (u128::from(t.elapsed_ms) * width as u128).div_ceil(u128::from(duration))
                    as usize;
                let label = format!("{} {}", t.task, t.recipe);
                Line::from(vec![
                    Span::raw(format!("{label:<28.28} {:>8} ", time(t.elapsed_ms))),
                    Span::raw(" ".repeat(from.min(width))),
                    Span::styled(
                        if app.preferences.symbols == SymbolPreference::Unicode {
                            "━"
                        } else {
                            "#"
                        }
                        .repeat(size.max(1).min(width.saturating_sub(from))),
                        accent,
                    ),
                ])
            })
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines), rows);
        frame.render_widget(
            Paragraph::new(
                "Saved run · wall time includes parallel work. Live events take priority.",
            )
            .style(muted)
            .wrap(Wrap { trim: true }),
            detail,
        );
        return;
    }
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(format!(" s {name} "), palette.selected()),
            Span::styled(" p Older  n Newer  r Latest  j/k Move", accent),
        ])),
        keys,
    );
    if state.order.is_empty() {
        frame.render_widget(
            Paragraph::new(
                "No readings for this metric. Use s to change metric or p for an older build.",
            )
            .wrap(Wrap { trim: true }),
            rows,
        );
        return;
    }
    let scroll = yoctui_model::file_browser_scroll(
        state.selection,
        usize::from(rows.height),
        state.order.len(),
    );
    let width = rows.width.saturating_sub(40).min(32);
    let max = metric.value(&report.tasks[state.order[0]]).unwrap_or(0);
    let text_width = usize::from(rows.width.saturating_sub(width + 13));
    let lines = state
        .order
        .iter()
        .enumerate()
        .skip(scroll.offset)
        .take(usize::from(rows.height))
        .map(|(i, &id)| {
            let row = &report.tasks[id];
            let selected = i == state.selection;
            let label = format!("{} {}", row.task.trim_start_matches("do_"), row.recipe);
            let style = if selected {
                palette.selected()
            } else if row.status == "FAILED" {
                palette.role(palette.error, Modifier::BOLD)
            } else {
                Style::default()
            };
            let mut spans = vec![Span::styled(
                format!(
                    "{} {label:<text_width$.text_width$} {:>9} ",
                    if selected { ">" } else { " " },
                    reading(metric, row)
                ),
                style,
            )];
            spans.extend(crate::level_bar::level_bar(
                width,
                metric.value(row).unwrap_or(0),
                max,
                app.preferences.symbols == SymbolPreference::Unicode,
                if selected {
                    palette.role(palette.success, Modifier::BOLD)
                } else {
                    accent
                },
                muted,
            ));
            Line::from(spans)
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines), rows);
    let r = &report.tasks[state.order[scroll.selection]];
    let lines = vec![
        Line::styled(format!("{} · {} · {}", r.recipe, r.task, r.status), heading),
        Line::from(format!(
            "Time {}  RSS {}  I/O {}",
            time(r.elapsed_ms),
            reading(CostMetric::PeakMemory, r),
            reading(CostMetric::DiskIo, r)
        )),
    ];
    frame.render_widget(Paragraph::new(lines), detail);
}
