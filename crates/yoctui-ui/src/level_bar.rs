//! A one-row meter for a known sample. The thumb position is the measured
//! fraction of the track, independent of frame rate and terminal width.
use super::*;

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
    let (line, thumb, empty) = if unicode {
        ("━", "●", "─")
    } else {
        ("=", "|", "-")
    };
    let mut parts = Vec::with_capacity(3);
    if filled != 0 {
        parts.push(Span::styled(line.repeat(filled - 1), active));
        parts.push(Span::styled(thumb, active.add_modifier(Modifier::BOLD)));
    }
    if filled < cells {
        parts.push(Span::styled(empty.repeat(cells - filled), track));
    }
    parts
}

fn filled_cells(cells: usize, value: u64, maximum: u64) -> usize {
    // Reserve a full track for a measured completion. Tiny nonzero
    // samples get one marker even when they are smaller than one cell.
    if maximum == 0 || value == 0 {
        0
    } else if value >= maximum {
        cells
    } else {
        ((u128::from(value) * cells as u128 / u128::from(maximum)) as usize).max(1)
    }
}

/// Use at most twelve color bands, regardless of the terminal width. Keep
/// the end marker at the exact same cell as the plain, low-color track.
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
    let Color::Rgb(r, g, b) = p.informational else {
        return level_bar(width, value, total, unicode, style, track);
    };
    let end = if app.build.status == BuildStatus::Completed {
        p.success
    } else {
        p.accent
    };
    let Color::Rgb(er, eg, eb) = end else {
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
    let mut spans = Vec::with_capacity(14);
    let mut start = 0;
    let length = filled.saturating_sub(1);
    for n in 1..=12 {
        let stop = length * n / 12;
        if stop > start {
            let mix =
                |a: u8, b: u8| ((usize::from(a) * (12 - n) + usize::from(b) * (n - 1)) / 11) as u8;
            let color = Color::Rgb(mix(r, er), mix(g, eg), mix(b, eb));
            spans.push(Span::styled("━".repeat(stop - start), style.fg(color)));
            start = stop;
        }
    }
    if filled != 0 {
        spans.push(Span::styled("●", style.fg(end)));
    }
    if filled < cells {
        spans.push(Span::styled(
            "─".repeat(cells - filled),
            Style::default().fg(p.inactive_border),
        ));
    }
    spans
}
