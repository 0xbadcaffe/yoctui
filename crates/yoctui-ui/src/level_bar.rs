//! Seven-eighth blocks leave a hairline between adjacent task rows.
//! A dark hatch every fourth cell divides the fill
//! into groups without adding a gap or allocating a separate span per cell.
use super::*;

pub(crate) fn block(index: usize, unicode: bool) -> &'static str {
    if !unicode {
        "#"
    } else if index % 4 == 3 {
        "▓"
    } else {
        "▇"
    }
}

pub(crate) fn empty(unicode: bool) -> &'static str {
    if unicode { "░" } else { "-" }
}

fn blocks(start: usize, end: usize, unicode: bool) -> String {
    let mut text = String::with_capacity((end - start) * block(0, unicode).len());
    for index in start..end {
        text.push_str(block(index, unicode));
    }
    text
}

pub(crate) fn level_bar(
    width: u16,
    value: u64,
    maximum: u64,
    unicode: bool,
    active: Style,
    track: Style,
) -> Vec<Span<'static>> {
    if width == 0 {
        return Vec::new();
    }
    let cells = usize::from(width);
    let filled = filled_cells(cells, value, maximum);
    let mut spans = Vec::with_capacity(2);
    if filled > 0 {
        spans.push(Span::styled(blocks(0, filled, unicode), active));
    }
    if filled < cells {
        spans.push(Span::styled(empty(unicode).repeat(cells - filled), track));
    }
    spans
}

pub(crate) fn filled_cells(cells: usize, value: u64, maximum: u64) -> usize {
    if maximum == 0 || value == 0 {
        0
    } else if value >= maximum {
        cells
    } else {
        // Show small samples, but never draw completion for an unfinished job.
        let measured = (u128::from(value) * cells as u128 / u128::from(maximum)) as usize;
        measured.max(usize::from(cells > 1))
    }
}

/// Keep the label outside the fill so it remains legible on monochrome terminals.
pub(crate) fn labeled(
    app: &App,
    width: u16,
    label: String,
    value: u64,
    total: u64,
    style: Style,
) -> Line<'static> {
    let p = ThemePalette::for_app(app);
    let mut line = Line::styled(label, style);
    let remaining = usize::from(width).saturating_sub(line.width());
    if remaining > 1 {
        line.push_span(" ");
        line.spans.extend(level_bar(
            (remaining - 1) as u16,
            value,
            total,
            app.preferences.symbols == SymbolPreference::Unicode,
            style,
            p.role(p.muted, Modifier::DIM),
        ));
    }
    line
}

/// Dashboard and Tasks use the same ten-cell scale with eighth-cell precision.
pub(crate) fn task(app: &App, progress: u8, style: Style) -> Line<'static> {
    const WIDTH: usize = 10;
    const PARTIAL: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let progress = progress.min(100);
    let units = usize::from(progress) * WIDTH * 8 / 100;
    let filled = units / 8;
    let partial = if unicode { PARTIAL[units % 8] } else { "" };
    let remaining = WIDTH - filled - usize::from(!partial.is_empty());
    let mut text = blocks(0, filled, unicode);
    text.push_str(partial);
    let p = ThemePalette::for_app(app);
    Line::from(vec![
        Span::styled(text, style),
        Span::styled(
            empty(unicode).repeat(remaining),
            p.role(p.muted, Modifier::DIM),
        ),
        Span::styled(format!(" {progress}%"), style),
    ])
}

/// At most twelve color bands. Use absolute cell positions so the hatching
/// stays aligned across color boundaries and as the build advances.
pub(crate) fn build_track(
    app: &App,
    width: u16,
    value: u64,
    total: u64,
    style: Style,
) -> Vec<Span<'static>> {
    let p = ThemePalette::for_app(app);
    let unicode = app.preferences.symbols == SymbolPreference::Unicode;
    let track = p.role(p.muted, Modifier::DIM);
    let cells = usize::from(width);
    let end = if app.build.status == BuildStatus::Completed {
        p.success
    } else {
        p.accent
    };
    let (Color::Rgb(r, g, b), Color::Rgb(er, eg, eb)) = (p.informational, end) else {
        return level_bar(width, value, total, unicode, style, track);
    };
    if !unicode
        || cells < 12
        || !matches!(
            app.theme,
            Theme::DarkPro | Theme::MidnightViolet | Theme::VscodeDark
        )
        || !matches!(
            app.build.status,
            BuildStatus::Running | BuildStatus::Completed
        )
    {
        return level_bar(width, value, total, unicode, style, track);
    }
    let filled = filled_cells(cells, value, total);
    let mut spans = Vec::with_capacity(13);
    let mut start = 0;
    for n in 1..=12 {
        let stop = filled * n / 12;
        if stop > start {
            let mix =
                |a: u8, b: u8| ((usize::from(a) * (12 - n) + usize::from(b) * (n - 1)) / 11) as u8;
            let color = Color::Rgb(mix(r, er), mix(g, eg), mix(b, eb));
            spans.push(Span::styled(blocks(start, stop, unicode), style.fg(color)));
            start = stop;
        }
    }
    if filled < cells {
        spans.push(Span::styled(
            empty(unicode).repeat(cells - filled),
            Style::default().fg(p.inactive_border),
        ));
    }
    spans
}
