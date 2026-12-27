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
    let filled = if maximum == 0 {
        0
    } else {
        (u128::from(value.min(maximum)) * cells as u128).div_ceil(u128::from(maximum)) as usize
    };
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
