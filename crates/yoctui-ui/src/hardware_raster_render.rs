//! Fit, zoom, and resample bounded Hardware rasters into terminal cells.

use super::*;
use std::{
    cell::RefCell,
    sync::{Arc, Weak},
};
use yoctui_model::{HardwareRaster, HardwareRgb};

mod mosaic;
mod page_text;

// Keep at most one viewport. Cache samples rather than painted cells so theme
// colors and the background at partially covered page edges stay current.
const MAX_CACHE_CELLS: usize = 65_536;
type Samples = [Option<HardwareRgb>; 8];

#[derive(Clone)]
struct CachedCell {
    origin: (usize, usize),
    pixels: Samples,
}

#[derive(Default)]
struct SampleCache {
    source: Weak<HardwareRaster>,
    scale: Option<RasterGeometry>,
    cells: Vec<Option<CachedCell>>,
}

thread_local! {
    static SAMPLES: RefCell<SampleCache> = RefCell::default();
}

impl SampleCache {
    fn prepare(&mut self, raster: &Arc<HardwareRaster>, geometry: RasterGeometry, area: Rect) {
        let scale = RasterGeometry {
            pan_x: 0,
            pan_y: 0,
            ..geometry
        };
        // A weak reference prevents address reuse without keeping a closed
        // document alive. Reloading even the same file gets a fresh raster.
        if self.source.as_ptr() != Arc::as_ptr(raster) || self.scale != Some(scale) {
            self.source = Arc::downgrade(raster);
            self.scale = Some(scale);
            self.cells.clear();
        }
        let count = usize::from(area.width) * usize::from(area.height);
        self.cells.resize(count.min(MAX_CACHE_CELLS), None);
    }

    fn samples(
        &mut self,
        raster: &HardwareRaster,
        geometry: RasterGeometry,
        area: Rect,
        column: u16,
        row: u16,
    ) -> Samples {
        let step = geometry.samples_per_column;
        let x = geometry.pan_x + usize::from(column) * step;
        let y = geometry.pan_y + usize::from(row) * step * 2;
        // Circular slots retain the overlapping rectangle when panning.
        // Check exact sample origins because the final step can be a partial cell.
        let width = usize::from(area.width);
        let slot = (y / (2 * step) % usize::from(area.height)) * width + x / step % width;
        let cached = self.cells.get_mut(slot);
        if let Some(Some(CachedCell { origin, pixels })) = cached.as_deref()
            && *origin == (x, y)
        {
            return *pixels;
        }
        let mut pixels = [None; 8];
        for (i, pixel) in pixels[..2 * step * step].iter_mut().enumerate() {
            *pixel = geometry.sample(raster, x + i % step, y + i / step);
        }
        if let Some(entry) = cached {
            *entry = Some(CachedCell {
                origin: (x, y),
                pixels,
            });
        }
        pixels
    }
}

pub(super) fn render_raster_preview(
    frame: &mut Frame,
    area: Rect,
    viewer: &yoctui_model::HardwareViewerState,
    raster: &Arc<HardwareRaster>,
    octants: bool,
) {
    let geometry = raster_geometry(area, viewer, raster, octants);
    let buffer = frame.buffer_mut();
    let labels = page_text::PageText::project(raster, geometry, area);
    let mut samples = Vec::with_capacity(usize::from(area.width));
    SAMPLES.with_borrow_mut(|cache| {
        cache.prepare(raster, geometry, area);
        for row in 0..area.height {
            samples.clear();
            samples.extend(
                (0..area.width).map(|column| cache.samples(raster, geometry, area, column, row)),
            );
            labels.mask(row, &mut samples);
            for (column, &pixels) in samples.iter().enumerate() {
                if let Some(cell) = buffer.cell_mut((area.x + column as u16, area.y + row)) {
                    if octants {
                        mosaic::paint_octants(cell, pixels);
                    } else {
                        paint_cell(cell, pixels[0], pixels[1]);
                    }
                }
            }
        }
    });
    labels.paint(buffer, area);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RasterGeometry {
    pub(crate) target_width: usize,
    pub(crate) target_height: usize,
    pub(crate) offset_x: usize,
    pub(crate) offset_y: usize,
    pan_x: usize,
    pan_y: usize,
    samples_per_column: usize,
}

pub(crate) fn raster_geometry(
    area: Rect,
    viewer: &yoctui_model::HardwareViewerState,
    raster: &yoctui_model::HardwareRaster,
    octants: bool,
) -> RasterGeometry {
    let samples_per_column = if octants { 2 } else { 1 };
    let samples_per_row = 2 * samples_per_column;
    let viewport_width = (usize::from(area.width) * samples_per_column).max(1);
    let viewport_height = (usize::from(area.height) * samples_per_row).max(1);
    let source_width = raster.width.max(1);
    let source_height = raster.height.max(1);
    let width_fit = viewport_width as f64 / source_width as f64;
    let fit = if viewer.fit_width {
        width_fit
    } else {
        width_fit.min(viewport_height as f64 / source_height as f64)
    };
    let scale = fit * f64::from(viewer.zoom_percent) / 100.0;
    let target_width = (source_width as f64 * scale).round().max(1.0) as usize;
    let target_height = (source_height as f64 * scale).round().max(1.0) as usize;
    RasterGeometry {
        target_width,
        target_height,
        offset_x: viewport_width.saturating_sub(target_width) / 2,
        offset_y: viewport_height.saturating_sub(target_height) / 2,
        pan_x: viewer
            .pan_x
            .saturating_mul(samples_per_column)
            .min(target_width.saturating_sub(viewport_width)),
        pan_y: viewer
            .pan_y
            .saturating_mul(samples_per_row)
            .min(target_height.saturating_sub(viewport_height)),
        samples_per_column,
    }
}

impl RasterGeometry {
    pub(crate) fn pan_cells(self) -> (usize, usize) {
        (
            self.pan_x.div_ceil(self.samples_per_column),
            self.pan_y.div_ceil(2 * self.samples_per_column),
        )
    }

    fn sample(
        self,
        raster: &yoctui_model::HardwareRaster,
        page_x: usize,
        page_y: usize,
    ) -> Option<yoctui_model::HardwareRgb> {
        let target_x = page_x.checked_sub(self.offset_x)?;
        let target_y = page_y.checked_sub(self.offset_y)?;
        if target_x >= self.target_width || target_y >= self.target_height {
            return None;
        }
        let source_x = sample_coordinate(target_x, self.target_width, raster.width);
        let source_y = sample_coordinate(target_y, self.target_height, raster.height);
        if self.samples_per_column == 2
            && (raster.width > self.target_width.saturating_mul(2)
                || raster.height > self.target_height.saturating_mul(2))
        {
            let spread_x = raster.width as f64 / self.target_width as f64 / 4.0;
            let spread_y = raster.height as f64 / self.target_height as f64 / 4.0;
            let samples = [
                bilinear_pixel(raster, source_x - spread_x, source_y - spread_y),
                bilinear_pixel(raster, source_x + spread_x, source_y - spread_y),
                bilinear_pixel(raster, source_x - spread_x, source_y + spread_y),
                bilinear_pixel(raster, source_x + spread_x, source_y + spread_y),
            ];
            return Some(mosaic::mean_color(&samples));
        }
        Some(bilinear_pixel(raster, source_x, source_y))
    }
}

fn sample_coordinate(target: usize, target_size: usize, source_size: usize) -> f64 {
    (((target as f64 + 0.5) * source_size as f64 / target_size as f64) - 0.5)
        .clamp(0.0, source_size.saturating_sub(1) as f64)
}

fn bilinear_pixel(
    raster: &yoctui_model::HardwareRaster,
    x: f64,
    y: f64,
) -> yoctui_model::HardwareRgb {
    let x = x.clamp(0.0, raster.width.saturating_sub(1) as f64);
    let y = y.clamp(0.0, raster.height.saturating_sub(1) as f64);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = x0.saturating_add(1).min(raster.width.saturating_sub(1));
    let y1 = y0.saturating_add(1).min(raster.height.saturating_sub(1));
    let horizontal = x - x0 as f64;
    let vertical = y - y0 as f64;
    let top_left = raster.pixels[y0 * raster.width + x0];
    let top_right = raster.pixels[y0 * raster.width + x1];
    let bottom_left = raster.pixels[y1 * raster.width + x0];
    let bottom_right = raster.pixels[y1 * raster.width + x1];
    if top_left == top_right && top_left == bottom_left && top_left == bottom_right {
        return top_left;
    }
    yoctui_model::HardwareRgb {
        red: blend_channel(
            top_left.red,
            top_right.red,
            bottom_left.red,
            bottom_right.red,
            horizontal,
            vertical,
        ),
        green: blend_channel(
            top_left.green,
            top_right.green,
            bottom_left.green,
            bottom_right.green,
            horizontal,
            vertical,
        ),
        blue: blend_channel(
            top_left.blue,
            top_right.blue,
            bottom_left.blue,
            bottom_right.blue,
            horizontal,
            vertical,
        ),
    }
}

fn blend_channel(
    top_left: u8,
    top_right: u8,
    bottom_left: u8,
    bottom_right: u8,
    horizontal: f64,
    vertical: f64,
) -> u8 {
    let top = f64::from(top_left) * (1.0 - horizontal) + f64::from(top_right) * horizontal;
    let bottom = f64::from(bottom_left) * (1.0 - horizontal) + f64::from(bottom_right) * horizontal;
    (top * (1.0 - vertical) + bottom * vertical).round() as u8
}

fn paint_cell(
    cell: &mut ratatui::buffer::Cell,
    top: Option<HardwareRgb>,
    bottom: Option<HardwareRgb>,
) {
    let color = |pixel: HardwareRgb| Color::Rgb(pixel.red, pixel.green, pixel.blue);
    match (top, bottom) {
        (Some(top), Some(bottom)) if top == bottom => cell.set_symbol(" ").set_bg(color(bottom)),
        (Some(top), Some(bottom)) => cell
            .set_symbol("▀")
            .set_fg(color(top))
            .set_bg(color(bottom)),
        (Some(top), None) => cell.set_symbol("▀").set_fg(color(top)),
        (None, Some(bottom)) => cell.set_symbol("▄").set_fg(color(bottom)),
        (None, None) => return,
    };
}

#[cfg(test)]
#[path = "tests/hardware_sample_cache.rs"]
mod tests;
