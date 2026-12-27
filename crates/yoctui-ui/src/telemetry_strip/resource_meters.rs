pub(crate) fn render_resource_meters(frame: &mut Frame, app: &App, area: Rect) -> bool {
    let telemetry = &app.host_telemetry;
    let history = &app.host_telemetry_history;
    let palette = ThemePalette::for_app(app);
    let muted = palette.role(palette.muted, Modifier::DIM);
    let mut label_style = Style::default().add_modifier(Modifier::BOLD);
    if !palette.attribute_only {
        label_style = label_style.fg(Color::White);
        if matches!(
            app.theme,
            Theme::WhiteClassic | Theme::VscodeLight | Theme::SoftLight
        ) {
            label_style = label_style.bg(palette.primary_foreground);
        }
    }
    let cpu = telemetry
        .cpu_utilization_percent
        .map(|value| value.min(100));
    let ram = utilization_percent(
        telemetry.memory_total_bytes,
        telemetry.memory_available_bytes,
    );
    let disk = app.workspace.build_dir.as_ref().and_then(|_| {
        utilization_percent(telemetry.disk_total_bytes, telemetry.disk_available_bytes)
    });
    let receive = telemetry.network_receive_bytes_per_second;
    let transmit = telemetry.network_transmit_bytes_per_second;
    // Use a common scale so the two plots show relative traffic in each direction.
    let network_peak = history
        .network_receive_bytes_per_second
        .iter()
        .chain(&history.network_transmit_bytes_per_second)
        .copied()
        .chain(receive)
        .chain(transmit)
        .max()
        .unwrap_or(1)
        .max(1);
    let styles = palette.widget_styles();
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let [receive_text, transmit_text] = [receive, transmit]
        .map(|value| value.map_or_else(|| "n/a".into(), crate::telemetry_gauges::format_rate));
    let percent = |value: Option<u8>, warning| {
        value.map_or_else(
            || "n/a".into(),
            |value| format!("{value}%{}", if value >= warning { " !" } else { "" }),
        )
    };
    let mut meters = [
        (
            "CPU",
            percent(cpu, RESOURCE_WARNING_PERCENT),
            cpu.map(u64::from),
            &history.cpu_percent,
            100,
            cpu.map_or(muted, |value| cpu_meter_style(app, value)),
        ),
        (
            "RAM",
            percent(ram, MEMORY_WARNING_PERCENT),
            ram.map(u64::from),
            &history.memory_percent,
            100,
            ram.map_or(muted, |value| memory_meter_style(app, value)),
        ),
        (
            "DISK",
            percent(disk, RESOURCE_WARNING_PERCENT),
            disk.map(u64::from),
            &history.build_filesystem_percent,
            100,
            disk.map_or(muted, |value| telemetry_meter_style(app, value)),
        ),
        (
            "RX",
            receive_text,
            receive,
            &history.network_receive_bytes_per_second,
            network_peak,
            styles.role(yoctui_model::WidgetRole::NetworkRx),
        ),
        (
            "TX",
            transmit_text,
            transmit,
            &history.network_transmit_bytes_per_second,
            network_peak,
            styles.role(yoctui_model::WidgetRole::NetworkTx),
        ),
    ];
    let show_charts = app.preferences.charts == yoctui_model::ChartPreference::Automatic;
    let plot_order = [2, 0, 1, 3, 4];
    let observed = plot_order.map(|index| show_charts && meters[index].2.is_some());
    let chart_reserve = 2 * observed.into_iter().filter(|present| *present).count() as u16;
    let mut text_widths = meters
        .each_ref()
        .map(|(label, reading, ..)| (2 + label.len() + reading.len()) as u16);
    if area.width < text_widths.iter().sum::<u16>() + chart_reserve {
        for ((label, reading, ..), width) in meters.iter_mut().zip(&mut text_widths) {
            *reading = reading.replace(' ', "");
            *width = (2 + label.len() + reading.len()) as u16;
        }
    }
    let Some(mut extra) = area.width.checked_sub(text_widths.iter().sum()) else {
        return false;
    };
    // Reserve one cell and a separator for each plot before distributing extra width.
    // Keep the disk plot first if the terminal cannot fit all five.
    let mut minimum_widths = text_widths;
    for (index, present) in plot_order.into_iter().zip(observed) {
        if present && extra >= 2 {
            minimum_widths[index] += 2;
            extra -= 2;
        }
    }
    let mut columns = Layout::horizontal([
        Constraint::Ratio(2, 12),
        Constraint::Ratio(2, 12),
        Constraint::Ratio(2, 12),
        Constraint::Ratio(3, 12),
        Constraint::Ratio(3, 12),
    ])
    .split(area);
    if columns
        .iter()
        .zip(minimum_widths)
        .any(|(column, width)| column.width < width)
    {
        columns = Layout::horizontal(std::array::from_fn::<_, 5, _>(|index| {
            Constraint::Length(
                minimum_widths[index] + extra / 5 + u16::from(index < (extra % 5).into()),
            )
        }))
        .split(area);
    }
    for (index, (label, reading, value, samples, ceiling, style)) in meters.into_iter().enumerate()
    {
        let chart_width = columns[index]
            .width
            .saturating_sub(text_widths[index] + 1)
            .min(16);
        let mut spans = vec![
            Span::styled(format!(" {label} "), label_style),
            Span::styled(&reading, if value.is_some() { style } else { muted }),
        ];
        if let Some(value) = value
            && chart_width > 0
            && show_charts
        {
            spans.push(Span::raw(" "));
            // A cursor shows the current level. Leave the newest two samples
            // beside it for context, and keep full sparklines for network rates.
            let bar = if index < 3 && chart_width >= 4 && unicode {
                chart_width - 1
            } else {
                0
            };
            spans.extend(crate::level_bar::level_bar(
                bar, value, ceiling, unicode, style, muted,
            ));
            spans.extend(resource_history(
                samples,
                value,
                ceiling,
                chart_width - bar,
                unicode,
                style,
                muted,
            ));
        }
        let column = columns[index];
        let line = Line::from(spans);
        let width = column.width.saturating_sub(1).max(line.width() as u16);
        frame.render_widget(
            Paragraph::new(line).style(palette.title_strip()),
            Rect { width, ..column },
        );
    }
    true
}

/// Pack two time samples into each Braille cell, filling each column from the bottom.
fn resource_history(
    samples: &std::collections::VecDeque<u64>,
    current: u64,
    ceiling: u64,
    width: u16,
    unicode: bool,
    observed: Style,
    idle: Style,
) -> Vec<Span<'static>> {
    let columns_per_cell = if unicode { 2 } else { 1 };
    let capacity = usize::from(width) * columns_per_cell;
    let append = samples.back().copied() != Some(current);
    let recent = capacity.saturating_sub(usize::from(append));
    let mut points = samples
        .iter()
        .skip(samples.len().saturating_sub(recent))
        .copied()
        .chain(append.then_some(current))
        .map(Some)
        .collect::<Vec<_>>();
    let padding = capacity.saturating_sub(points.len());
    let mut cells = Vec::with_capacity(usize::from(width));
    if padding != 0 {
        points.splice(0..0, std::iter::repeat_n(None, padding));
    }
    let level = |sample: u64| {
        let ceiling = u128::from(ceiling.max(1));
        (u128::from(sample) * 4).div_ceil(ceiling).min(4) as usize
    };
    for pair in points.chunks_exact(columns_per_cell) {
        if pair.iter().all(Option::is_none) {
            cells.push(Span::raw(" "));
            continue;
        }
        let style = if pair.iter().flatten().all(|value| *value == 0) {
            idle
        } else {
            observed
        };
        let glyph = if unicode {
            const LEFT: [u32; 5] = [0x40, 0x40, 0x44, 0x46, 0x47];
            const RIGHT: [u32; 5] = [0x80, 0x80, 0xa0, 0xb0, 0xb8];
            let left = pair[0].map_or(0, |value| LEFT[level(value)]);
            let right = pair[1].map_or(0, |value| RIGHT[level(value)]);
            char::from_u32(0x2800 | left | right).unwrap_or(' ')
        } else {
            const ASCII: &[u8; 5] = b".-=+#";
            char::from(ASCII[pair[0].map_or(0, level)])
        };
        cells.push(Span::styled(glyph.to_string(), style));
    }
    cells
}
