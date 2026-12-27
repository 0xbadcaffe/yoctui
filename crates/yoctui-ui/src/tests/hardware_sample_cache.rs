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

#[test]
fn hardware_pdf_text_keeps_table_colors_and_clips_to_the_panned_viewport() {
    use ratatui::buffer::Buffer;
    let mut raster = image(12);
    let source = Arc::get_mut(&mut raster).unwrap();
    let paper = HardwareRgb {
        red: 0,
        green: 75,
        blue: 145,
    };
    let ink = HardwareRgb {
        red: 255,
        green: 255,
        blue: 255,
    };
    source.pdf_lines.push(yoctui_model::HardwarePageLine {
        x: 4..20,
        y: 8..12,
        text: "Register".into(),
        paper,
        ink,
    });
    for step in [1, 2] {
        let area = Rect::new(3, 2, 5, 3);
        let g = RasterGeometry {
            target_width: 39,
            target_height: 67,
            offset_x: 0,
            offset_y: 0,
            pan_x: 4 + 2 * step,
            pan_y: 8,
            samples_per_column: step,
        };
        let page = page_text::PageText::project(&raster, g, area);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 10, 8));
        page.paint(&mut buffer, area);
        let row = area.y + (2 / (step * 2)) as u16;
        assert_eq!(buffer[(3, row)].symbol(), "g");
        assert_eq!(buffer[(7, row)].symbol(), "e");
        assert_eq!(buffer[(8, row)].symbol(), " ");
        assert_eq!(buffer[(3, row)].bg, Color::Rgb(0, 75, 145));
        assert_eq!(buffer[(3, row)].fg, Color::Rgb(255, 255, 255));
        let mut samples = [[None; 8]; 5];
        page.mask(0, &mut samples);
        assert_eq!(samples[0][0], Some(paper));
        // The native pixel data is never overwritten by the text overlay.
        assert_eq!(raster.pixels[0].blue, 12);
    }
}
