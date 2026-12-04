pub(crate) fn render_resource_meters(frame: &mut Frame, app: &App, area: Rect) -> bool {
    let telemetry = &app.host_telemetry;
    let history = &app.host_telemetry_history;
    let palette = ThemePalette::for_app(app);
    let muted = palette.role(palette.muted, Modifier::DIM);
    let cpu = telemetry
        .cpu_utilization_percent
        .map(|value| value.min(100));
    let ram = utilization_percent(
        telemetry.memory_total_bytes,
        telemetry.memory_available_bytes,
    );
    let receive = telemetry.network_receive_bytes_per_second;
    let transmit = telemetry.network_transmit_bytes_per_second;
    // Use a common scale so the two bars show relative traffic in each direction.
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
    let meters = [
        (
            "CPU",
            percent(cpu, RESOURCE_WARNING_PERCENT),
            cpu.map(u64::from),
            100,
            cpu.map_or(muted, |value| cpu_meter_style(app, value)),
        ),
        (
            "RAM",
            percent(ram, MEMORY_WARNING_PERCENT),
            ram.map(u64::from),
            100,
            ram.map_or(muted, |value| memory_meter_style(app, value)),
        ),
        (
            "RX",
            receive_text,
            receive,
            network_peak,
            styles.role(yoctui_model::WidgetRole::NetworkRx),
        ),
        (
            "TX",
            transmit_text,
            transmit,
            network_peak,
            styles.role(yoctui_model::WidgetRole::NetworkTx),
        ),
    ];
    let text_widths = meters
        .each_ref()
        .map(|(label, reading, ..)| (2 + label.len() + reading.len()) as u16);
    // Keep measured utilization bars legible at two cells, plus their spacing.
    let mut minimum_widths = text_widths;
    minimum_widths[0] += 4 * u16::from(cpu.is_some());
    minimum_widths[1] += 4 * u16::from(ram.is_some());
    let Some(extra) = area.width.checked_sub(minimum_widths.iter().sum()) else {
        return false;
    };
    let mut columns = Layout::horizontal([
        Constraint::Ratio(2, 10),
        Constraint::Ratio(2, 10),
        Constraint::Ratio(3, 10),
        Constraint::Ratio(3, 10),
    ])
    .split(area);
    if columns
        .iter()
        .zip(minimum_widths)
        .any(|(column, width)| column.width < width)
    {
        columns = Layout::horizontal(std::array::from_fn::<_, 4, _>(|index| {
            Constraint::Length(
                minimum_widths[index] + extra / 4 + u16::from(index < (extra % 4).into()),
            )
        }))
        .split(area);
    }
    let network_bar_width = columns[2]
        .width
        .saturating_sub(text_widths[2] + 1)
        .min(columns[3].width.saturating_sub(text_widths[3] + 1));
    for (index, (label, reading, value, ceiling, style)) in meters.into_iter().enumerate() {
        let text = format!(" {label} {reading}");
        let bar_width = if index >= 2 {
            network_bar_width
        } else {
            columns[index].width.saturating_sub(text.len() as u16 + 2)
        }
        .min(16);
        let mut spans = vec![Span::styled(
            text,
            if value.is_some() { style } else { muted },
        )];
        if let Some(value) = value
            && bar_width > 0
        {
            let steps = if unicode { 2 } else { 1 };
            let capacity = u128::from(bar_width) * steps;
            let filled = (u128::from(value) * capacity)
                .div_ceil(u128::from(ceiling))
                .min(capacity);
            let whole = (filled / steps) as usize;
            let half = filled % steps != 0;
            spans.push(Span::raw(" "));
            spans.push(Span::styled(
                if unicode { "⣿" } else { "#" }.repeat(whole),
                style,
            ));
            if half {
                spans.push(Span::styled("⡇", style));
            }
            spans.push(Span::styled(
                if unicode { "⠂" } else { "." }
                    .repeat(usize::from(bar_width) - whole - usize::from(half)),
                muted,
            ));
        }
        frame.render_widget(Line::from(spans), columns[index]);
    }
    true
}
