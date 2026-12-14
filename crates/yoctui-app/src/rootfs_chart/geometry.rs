//! Geometry in Braille dots (two columns by four rows per terminal cell).
use super::{ROOTFS_PIE_SLICES, RootfsPie};
use std::f64::consts::TAU;

pub struct RootfsPieGeometry {
    cx: f64,
    cy: f64,
    radius: f64,
    hole: f64,
    selected: usize,
    ends: [f64; ROOTFS_PIE_SLICES],
}

impl RootfsPieGeometry {
    pub fn new(pie: &RootfsPie<'_>, width: u16, height: u16) -> Self {
        let cx = f64::from(width);
        let cy = f64::from(height) * 2.0;
        let radius = cx.min(cy);
        let mut ends = [0.0; ROOTFS_PIE_SLICES];
        let mut sum = 0.0;
        let total = pie.slices.iter().map(|s| s.bytes as f64).sum::<f64>();
        if total > 0.0 {
            for (end, slice) in ends.iter_mut().zip(&pie.slices) {
                sum += slice.bytes as f64;
                *end = sum / total * TAU;
            }
        }
        Self {
            cx,
            cy,
            radius,
            hole: radius * 0.38,
            selected: pie.selected,
            ends,
        }
    }

    fn start(&self, index: usize) -> f64 {
        if index == 0 {
            0.0
        } else {
            self.ends[index - 1]
        }
    }

    /// A badge must never cover another slice, even for very small packages.
    pub fn badge(&self, index: usize) -> Option<(u16, u16)> {
        let angle = (self.start(index) + self.ends[index]) / 2.0;
        for scale in [0.68, 0.79, 0.55] {
            let x = ((self.cx + angle.sin() * self.radius * scale) / 2.0) as u16;
            let y = ((self.cy - angle.cos() * self.radius * scale) / 4.0) as u16;
            if self.cell(x, y).is_some_and(|(owner, _)| owner == index) {
                return Some((x, y));
            }
        }
        None
    }

    pub fn center_contains(&self, x: u16, y: u16) -> bool {
        let dx = f64::from(x) * 2.0 + 1.0 - self.cx;
        let dy = f64::from(y) * 4.0 + 2.0 - self.cy;
        dx * dx + dy * dy < self.hole * self.hole
    }

    /// Resolve the single foreground color and dot mask a terminal can show.
    /// Hit tests use this exact result, including separators and the raised rim.
    pub fn cell(&self, col: u16, row: u16) -> Option<(usize, u8)> {
        let mut masks = [0u8; ROOTFS_PIE_SLICES];
        for (column, bits) in [[1, 2, 4, 64], [8, 16, 32, 128]].iter().enumerate() {
            for (line, bit) in bits.iter().enumerate() {
                let x = f64::from(col) * 2.0 + column as f64 + 0.5 - self.cx;
                let y = f64::from(row) * 4.0 + line as f64 + 0.5 - self.cy;
                let distance = x * x + y * y;
                if distance > self.radius * self.radius || distance < self.hole * self.hole {
                    continue;
                }
                let angle = x.atan2(-y).rem_euclid(TAU);
                let Some(i) = self.ends.iter().position(|&end| angle < end) else {
                    continue;
                };
                let rim = if i == self.selected {
                    self.radius
                } else {
                    self.radius * 0.91
                };
                let start = self.start(i);
                let span = self.ends[i] - start;
                let gap = (0.85 / self.radius).min(span * 0.12);
                if distance <= rim * rim
                    && (span == TAU || (angle >= start + gap && angle < self.ends[i] - gap))
                {
                    masks[i] |= bit;
                }
            }
        }
        masks
            .into_iter()
            .enumerate()
            .filter(|(_, mask)| *mask != 0)
            .max_by_key(|(_, mask)| mask.count_ones())
    }
}
