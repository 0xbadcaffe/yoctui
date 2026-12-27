//! Align native glyphs with a PDF page at the current scale and scroll position.
use super::*;
use ratatui::buffer::Buffer;
use std::ops::Range;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use yoctui_model::HardwarePageLine;

struct Label<'a> {
    source: &'a HardwarePageLine,
    x: Range<usize>,
    y: Range<usize>,
    row: usize,
    column: usize,
    width: usize,
}

pub(super) struct PageText<'a> {
    labels: Vec<Label<'a>>,
    step: usize,
    origin: (usize, usize),
}

impl<'a> PageText<'a> {
    pub(super) fn project(raster: &'a HardwareRaster, g: RasterGeometry, area: Rect) -> Self {
        let step = g.samples_per_column;
        let mut labels = Vec::new();
        let project = |range: &Range<usize>, offset, size, target| {
            let scale = target as f64 / size as f64;
            offset + (range.start as f64 * scale).floor() as usize
                ..offset + (range.end as f64 * scale).ceil() as usize
        };
        for line in &raster.pdf_lines {
            let x = project(&line.x, g.offset_x, raster.width, g.target_width);
            let y = project(&line.y, g.offset_y, raster.height, g.target_height);
            if y.end <= g.pan_y || y.start >= g.pan_y + 2 * step * usize::from(area.height) {
                continue;
            }
            let width = line.text.width();
            let span = x.len().div_ceil(step);
            // A miniature diagram label must never cover an adjacent symbol.
            if width == 0 || width > span + 2 || y.len() < step {
                continue;
            }
            // Preserve the left edge of paragraphs and table columns. Large
            // centered headings can have a much wider box than their glyphs.
            let centered = (line.x.start + line.x.end).abs_diff(raster.width) <= 3
                && line.y.len() * 50 > raster.height;
            let column = x.start / step
                + if centered {
                    span.saturating_sub(width) / 2
                } else {
                    0
                };
            let row = (y.start + y.end) / (4 * step);
            labels.push(Label {
                source: line,
                x,
                y,
                row,
                column,
                width,
            });
        }
        labels.sort_unstable_by_key(|l| (l.row, l.column));
        let mut occupied = None;
        labels.retain(|l| {
            if occupied.is_some_and(|(row, end)| row == l.row && l.column < end) {
                return false;
            }
            occupied = Some((l.row, l.column + l.width));
            true
        });
        Self {
            labels,
            step,
            origin: (g.pan_x, g.pan_y),
        }
    }

    // Clear only covered subpixels, before quantization. This preserves rules,
    // artwork and unlabelled cells, and leaves the immutable sample cache intact.
    pub(super) fn mask(&self, row: u16, cells: &mut [Samples]) {
        let (left, top) = self.origin;
        let y = top + usize::from(row) * 2 * self.step;
        for l in &self.labels {
            // The filter footprint may extend above/below the glyph box.
            let pad = usize::from(self.step == 2);
            let rows = y.max(l.y.start.saturating_sub(pad))..(l.y.end + pad).min(y + 2 * self.step);
            let columns = left.max(l.x.start)..l.x.end.min(left + self.step * cells.len());
            for sy in rows {
                for sx in columns.clone() {
                    let col = sx - left;
                    cells[col / self.step][(sy - y) * self.step + col % self.step] =
                        Some(l.source.paper);
                }
            }
        }
    }

    pub(super) fn paint(&self, buffer: &mut Buffer, area: Rect) {
        let (left, top) = (self.origin.0 / self.step, self.origin.1 / (2 * self.step));
        let rgb = |c: HardwareRgb| Color::Rgb(c.red, c.green, c.blue);
        for l in &self.labels {
            if l.row < top
                || l.row >= top + usize::from(area.height)
                || l.column + l.width <= left
                || l.column >= left + usize::from(area.width)
            {
                continue;
            }
            let mut style = Style::default()
                .fg(rgb(l.source.ink))
                .bg(rgb(l.source.paper));
            if l.y.len() > 4 * self.step || l.source.paper.green < 128 {
                style = style.add_modifier(Modifier::BOLD);
            }
            let mut column = l.column;
            let mut text = l.source.text.as_str();
            while column < left
                && let Some(ch) = text.chars().next()
            {
                column += ch.width().unwrap_or(0);
                text = &text[ch.len_utf8()..];
            }
            if let Some(x) = column
                .checked_sub(left)
                .filter(|x| *x < usize::from(area.width))
            {
                buffer.set_stringn(
                    area.x + x as u16,
                    area.y + (l.row - top) as u16,
                    text,
                    usize::from(area.width) - x,
                    style,
                );
            }
        }
    }
}
