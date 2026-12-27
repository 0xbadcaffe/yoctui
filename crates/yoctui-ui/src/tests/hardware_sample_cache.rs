use super::*;

fn image(blue: u8) -> Arc<HardwareRaster> {
    Arc::new(HardwareRaster {
        pdf_lines: Vec::new(),
        width: 39,
        height: 67,
        pixels: (0..39 * 67)
            .map(|index| HardwareRgb {
                red: (index % 39) as u8,
                green: (index / 39) as u8,
                blue,
            })
            .collect(),
    })
}

#[test]
fn hardware_cached_samples_follow_pan_resize_zoom_and_document_reload() {
    let mut cache = SampleCache::default();
    for blue in [0, 255] {
        let raster = image(blue);
        for step in [2, 1] {
            for (width, height, x, y, scale) in [
                (9, 5, 0, 0, 1),
                (9, 5, 2, 8, 1),
                (9, 5, 2, 9, 1),
                (9, 5, 0, 0, 1),
                (12, 6, 0, 0, 2),
                (12, 6, 0, 0, 1),
                (9, 5, 0, 0, 1),
            ] {
                let area = Rect::new(0, 0, width, height);
                let geometry = RasterGeometry {
                    target_width: 39 * scale,
                    target_height: 67 * scale,
                    offset_x: 0,
                    offset_y: 0,
                    pan_x: x,
                    pan_y: y,
                    samples_per_column: step,
                };
                cache.prepare(&raster, geometry, area);
                for row in 0..height {
                    for column in 0..width {
                        let actual = cache.samples(&raster, geometry, area, column, row);
                        for (index, &pixel) in actual[..2 * step * step].iter().enumerate() {
                            let left = x + usize::from(column) * step + index % step;
                            let top = y + usize::from(row) * 2 * step + index / step;
                            assert_eq!(pixel, geometry.sample(&raster, left, top));
                        }
                    }
                }
            }
        }
        drop(raster);
        assert!(cache.source.upgrade().is_none());
    }
}
