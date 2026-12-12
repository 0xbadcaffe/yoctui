//! Draw eight raster samples in a terminal cell using two colors.

use super::*;

// Unicode assigns octants in mask order, skipping shapes already encoded.
// https://www.unicode.org/Public/16.0.0/ucd/UnicodeData.txt
const EXISTING: [(u8, char); 26] = [
    (0x00, ' '),
    (0x01, '\u{1cea8}'),
    (0x02, '\u{1ceab}'),
    (0x03, '\u{1fb82}'),
    (0x05, '▘'),
    (0x0a, '▝'),
    (0x0f, '▀'),
    (0x14, '\u{1fbe6}'),
    (0x28, '\u{1fbe7}'),
    (0x3f, '\u{1fb85}'),
    (0x40, '\u{1cea3}'),
    (0x50, '▖'),
    (0x55, '▌'),
    (0x5a, '▞'),
    (0x5f, '▛'),
    (0x80, '\u{1cea0}'),
    (0xa0, '▗'),
    (0xa5, '▚'),
    (0xaa, '▐'),
    (0xaf, '▜'),
    (0xc0, '▂'),
    (0xf0, '▄'),
    (0xf5, '▙'),
    (0xfa, '▟'),
    (0xfc, '▆'),
    (0xff, '█'),
];

const fn octant_table() -> [char; 256] {
    let mut glyphs = [' '; 256];
    let mut skipped = 0;
    let mut mask = 0;
    while mask < glyphs.len() {
        if EXISTING[skipped].0 as usize == mask {
            glyphs[mask] = EXISTING[skipped].1;
            skipped += 1;
        } else {
            glyphs[mask] = char::from_u32(0x1cd00 + (mask - skipped) as u32).unwrap();
        }
        mask += 1;
    }
    glyphs
}

const OCTANTS: [char; 256] = octant_table();

#[derive(Default)]
struct ColorMean {
    red: u16,
    green: u16,
    blue: u16,
    count: u16,
}

impl ColorMean {
    fn add(&mut self, pixel: HardwareRgb) {
        self.red += u16::from(pixel.red);
        self.green += u16::from(pixel.green);
        self.blue += u16::from(pixel.blue);
        self.count += 1;
    }

    fn rgb(&self) -> HardwareRgb {
        let round = |total| ((total + self.count / 2) / self.count) as u8;
        HardwareRgb {
            red: round(self.red),
            green: round(self.green),
            blue: round(self.blue),
        }
    }
}

pub(super) fn mean_color(pixels: &[HardwareRgb]) -> HardwareRgb {
    let mut mean = ColorMean::default();
    for &color in pixels {
        mean.add(color);
    }
    mean.rgb()
}

pub(super) fn paint_octants(cell: &mut ratatui::buffer::Cell, samples: [Option<HardwareRgb>; 8]) {
    let Some(first) = samples.iter().copied().flatten().next() else {
        return;
    };
    let background = match cell.bg {
        Color::Rgb(red, green, blue) => HardwareRgb { red, green, blue },
        _ => first,
    };
    let pixels = samples.map(|pixel| pixel.unwrap_or(background));
    let color = |pixel: HardwareRgb| Color::Rgb(pixel.red, pixel.green, pixel.blue);
    if pixels.iter().all(|&pixel| pixel == first) {
        cell.set_symbol(" ").set_bg(color(first));
        return;
    }

    // Split across the channel with the most contrast so a thin stroke keeps
    // its own foreground even when most samples are the paper color.
    let channels = |pixel: HardwareRgb| [pixel.red, pixel.green, pixel.blue];
    let mut darkest = [u8::MAX; 3];
    let mut lightest = [0; 3];
    for pixel in pixels {
        for (channel, value) in channels(pixel).into_iter().enumerate() {
            darkest[channel] = darkest[channel].min(value);
            lightest[channel] = lightest[channel].max(value);
        }
    }
    let axis = (0..3).max_by_key(|&i| lightest[i] - darkest[i]).unwrap();
    let threshold = darkest[axis].midpoint(lightest[axis]);
    let mut ink = ColorMean::default();
    let mut paper = ColorMean::default();
    let mut mask = 0;
    for (i, pixel) in pixels.into_iter().enumerate() {
        if channels(pixel)[axis] <= threshold {
            ink.add(pixel);
            mask |= 1 << i;
        } else {
            paper.add(pixel);
        }
    }
    cell.set_char(OCTANTS[mask])
        .set_fg(color(ink.rgb()))
        .set_bg(color(paper.rgb()));
}

#[cfg(test)]
#[path = "../tests/hardware_octants.rs"]
mod tests;
