//! Two vertical pixels per cell. Leave the working dashboard its full minimum
//! height and never require a font patch, a graphics protocol or a new timer.
use super::*;

type Rgb = [u8; 3];

fn mix(a: Rgb, b: Rgb, amount: i32) -> Rgb {
    let t = amount.clamp(0, 100);
    std::array::from_fn(|i| ((i32::from(a[i]) * (100 - t) + i32::from(b[i]) * t) / 100) as u8)
}

const INK: Rgb = [10, 14, 37];
const LETTERS: [[u8; 9]; 6] = [
    [99, 99, 99, 119, 62, 28, 28, 28, 28],
    [62, 127, 99, 99, 99, 99, 99, 127, 62],
    [63, 127, 96, 96, 96, 96, 96, 127, 63],
    [127, 127, 28, 28, 28, 28, 28, 28, 28],
    [99, 99, 99, 99, 99, 99, 99, 127, 62],
    [127, 127, 28, 28, 28, 28, 28, 127, 127],
];

fn letter(x: i32, y: i32) -> bool {
    let x = x - (8 - y) / 5;
    (0..48).contains(&x)
        && (0..9).contains(&y)
        && LETTERS[x as usize / 8][y as usize] & (128 >> (x % 8)) != 0
}

fn noise(x: i32, y: i32) -> i32 {
    let k = (x * 277 + y * 101) as u32;
    let n = k.wrapping_mul(0x9e37_79b9);
    ((n ^ (n >> 13)).wrapping_mul(0x85eb_ca6b) >> 24) as i32
}

// Heights in a 24-pixel design grid. Interpolate along the skyline so the
// mountain passes always frame the sun, even with the inspector open.
fn ridge(points: &[i32], u: i32) -> i32 {
    let scaled = u * (points.len() as i32 - 1);
    let i = scaled as usize / 1000;
    points[i] + (points[i + 1] - points[i]) * (scaled % 1000) / 1000
}

#[derive(Clone, Copy, PartialEq)]
struct Scene {
    width: i32,
    height: i32,
    violet: bool,
}

impl Scene {
    fn column(&self, x: i32) -> impl Fn(i32) -> Color + '_ {
        let u = 1000 * x / self.width;
        let dx = x - (self.width * 73 / 100).max(63);
        let sun = self.height * 32 / 100;
        let far =
            ridge(&[12, 9, 16, 8, 12, 9, 14, 7, 12, 15, 14, 10, 13, 7, 11], u) + noise(x, 3) / 128;
        let near = ridge(
            &[11, 12, 15, 13, 16, 12, 6, 13, 16, 19, 20, 19, 15, 6, 13, 9],
            u,
        ) + noise(x, 4) / 128;
        let shore = ridge(&[17, 16, 21, 18, 22, 20, 18, 21, 22, 25, 26, 23, 19, 17], u);
        let peak = if self.violet {
            [132, 87, 194]
        } else {
            [42, 126, 168]
        };
        let left = self.width / 6 - 11;
        move |y| {
            let v = y * 24 / self.height;
            let dy = y - self.height * 45 / 100;
            let mut rgb = if v < 10 {
                mix([19, 25, 81], peak, v * 10)
            } else {
                mix(peak, [255, 150, 130], (v - 10) * 13)
            };
            let glow = 100 - dx.abs() * 155 / self.width - (v - 14).abs() * 4;
            rgb = mix(rgb, [255, 106, 124], glow);
            if v < 9 && noise(x, y) < 5 {
                rgb = mix(rgb, [255, 245, 225], 50 + x % 28);
            }
            if dx * dx + dy * dy <= sun * sun && !(dy >= 0 && dy % 3 == 0) {
                rgb = mix([255, 252, 187], [255, 149, 103], (dy + sun) * 50 / sun);
            }
            if v >= far {
                rgb = mix(peak, [248, 128, 157], (v - far) * 7);
            }
            if v >= 17 {
                rgb = mix(peak, [32, 37, 99], (v - 17) * 13);
                let glint = noise(x / 2, v) / 19 - dx.abs();
                if glint > 0 {
                    rgb = mix(rgb, [255, 186, 132], glint * 9 + 18);
                }
            }
            if v >= near {
                rgb = mix([31, 34, 85], peak, (v - near) * 4);
                if v == near && (u < 730) == (x % 5 < 3) {
                    rgb = mix(rgb, peak, 54);
                }
            }
            if v >= shore || v >= shore - noise(x, 5) / 70 && shore <= 21 {
                rgb = INK;
            }
            let (lx, ly) = (x - left, y - (self.height - 12) / 2);
            rgb = mix(rgb, INK, (left + 48 - x) * 5 + 40);
            // A perspective floor under the logo fades into the shoreline.
            if x < left + 51 && v >= 18 {
                let lane = (lx - 22).abs();
                let spacing = 6 + (v - 18) * 2;
                let grid = (2 * lane + 1) % (2 * spacing) <= 2 || matches!(v, 18 | 20 | 23);
                if grid {
                    rgb = mix(INK, [117, 86, 218], 18 + (v - 18) * 5);
                }
            }
            // Circuit traces along the left edge of the nameplate.
            if x < left - 2 && (ly == 1 || ly == 4 || ly == 7) && x < left - (ly - 4).abs() - 2 {
                rgb = if x == left - (ly - 4).abs() - 3 {
                    [97, 222, 255]
                } else {
                    [47, 52, 113]
                };
            }
            if letter(lx, ly - 2) {
                rgb = [68, 40, 137];
            }
            if letter(lx, ly - 1) {
                rgb = [113, 61, 182];
            }
            if letter(lx, ly) {
                rgb = match ly {
                    0..=3 => mix([250, 255, 255], [80, 213, 255], ly * 32),
                    4 => [77, 123, 231],
                    _ => mix([248, 162, 255], [162, 134, 255], (ly - 5) * 31),
                };
            }
            Color::Rgb(rgb[0], rgb[1], rgb[2])
        }
    }
}

// Keep just the last size and palette. A frame now copies cached cell
// colors and repaints a few lights instead of recomputing every pixel.
struct Landscape {
    scene: Scene,
    pixels: Vec<(Color, Color)>,
    lights: Vec<(u16, u16)>,
}

impl Landscape {
    fn new(scene: Scene) -> Self {
        let width = scene.width as usize;
        let height = scene.height as usize / 2;
        let mut pixels = vec![(Color::Reset, Color::Reset); width * height];
        let mut lights = Vec::new();
        for x in 0..width {
            let pixel = scene.column(x as i32);
            for row in 0..height {
                let y = row as i32 * 2;
                pixels[row * width + x] = (pixel(y + 1), pixel(y));
                if y * 24 < scene.height * 6 && x > width / 6 + 43 && noise(x as i32, y) < 5 {
                    lights.push((x as u16, row as u16));
                }
            }
        }
        Self {
            scene,
            pixels,
            lights,
        }
    }

    fn paint(&self, frame: &mut Frame, area: Rect, phase: usize) {
        let buffer = frame.buffer_mut();
        let stride = usize::from(buffer.area.width);
        let start =
            usize::from(area.y - buffer.area.y) * stride + usize::from(area.x - buffer.area.x);
        for (row, colors) in self
            .pixels
            .chunks_exact(usize::from(area.width))
            .enumerate()
        {
            let offset = start + row * stride;
            for (cell, &(fg, bg)) in buffer.content[offset..offset + colors.len()]
                .iter_mut()
                .zip(colors)
            {
                cell.set_symbol("▄").set_fg(fg).set_bg(bg);
            }
        }
        if !self.lights.is_empty() {
            let (x, y) = self.lights[phase % self.lights.len()];
            buffer[(area.x + x, area.y + y)].set_bg(Color::Rgb(255, 246, 210));
        }
    }
}

thread_local! {
    static LAST: std::cell::RefCell<Option<Landscape>> = const {std::cell::RefCell::new(None)};
}

pub(super) fn render(frame: &mut Frame, app: &App, area: Rect) -> Rect {
    let height = area.height.saturating_sub(27).min(12);
    if height < 8 || area.width < 82 || !crate::retro::enabled(app) {
        return area;
    }
    let scene = Scene {
        width: i32::from(area.width),
        height: i32::from(height) * 2,
        violet: app.theme == Theme::MidnightViolet,
    };
    let phase = if app.reduced_motion {
        0
    } else {
        (app.animation_frame / 8) as usize
    };
    LAST.with_borrow_mut(|slot| {
        if let Some(cached) = slot.as_ref()
            && cached.scene == scene
        {
            cached.paint(frame, area, phase);
        } else {
            slot.insert(Landscape::new(scene)).paint(frame, area, phase);
        }
    });
    let buffer = frame.buffer_mut();
    let platform = ["DISTRO", "MACHINE"]
        .iter()
        .filter_map(|key| app.workspace.variables.get(*key))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("  ·  ");
    let label = crate::widgets::bounded_cell_text(&platform, 44);
    let center = area.x + area.width / 6 + 14;
    buffer.set_string(
        center - (Line::from(label.as_str()).width() / 2) as u16,
        area.y + height / 2 + 3,
        label,
        Style::default()
            .fg(Color::Rgb(211, 193, 255))
            .bg(Color::Rgb(10, 14, 37)),
    );
    Rect {
        y: area.y + height,
        height: area.height - height,
        ..area
    }
}
