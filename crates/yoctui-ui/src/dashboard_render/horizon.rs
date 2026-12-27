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

struct Scene {
    width: i32,
    height: i32,
    phase: i32,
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
                mix([30, 32, 87], peak, v * 10)
            } else {
                mix(peak, [255, 150, 130], (v - 10) * 13)
            };
            let glow = 100 - dx.abs() * 155 / self.width - (v - 14).abs() * 4;
            rgb = mix(rgb, [255, 106, 124], glow);
            if v < 9 && noise(x, y) < 5 {
                rgb = mix(rgb, [255, 245, 225], 48 + (x + self.phase) % 28);
            }
            if dx * dx + dy * dy <= sun * sun && !(dy > 1 && dy % 3 == 0) {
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
            if letter(lx, ly - 1) {
                rgb = [92, 71, 180];
            }
            if letter(lx, ly) {
                rgb = mix([242, 253, 255], [84, 224, 255], ly * 12);
            }
            Color::Rgb(rgb[0], rgb[1], rgb[2])
        }
    }
}

pub(super) fn render(frame: &mut Frame, app: &App, area: Rect) -> Rect {
    let height = area.height.saturating_sub(27).min(12);
    if height < 8
        || area.width < 82
        || !app.color_enabled
        || !matches!(
            app.theme,
            Theme::DarkPro | Theme::MidnightViolet | Theme::VscodeDark
        )
        || app.preferences.symbols != SymbolPreference::Unicode
        || app.preferences.density == yoctui_model::UiDensity::Compact
    {
        return area;
    }
    let scene = Scene {
        width: i32::from(area.width),
        height: i32::from(height) * 2,
        phase: if app.reduced_motion {
            0
        } else {
            (app.animation_frame / 4 % 28) as i32
        },
        violet: app.theme == Theme::MidnightViolet,
    };
    let buffer = frame.buffer_mut();
    for x in 0..area.width {
        let pixel = scene.column(i32::from(x));
        for y in 0..height {
            let top = i32::from(y) * 2;
            buffer[(area.x + x, area.y + y)]
                .set_symbol("▄")
                .set_fg(pixel(top + 1))
                .set_bg(pixel(top));
        }
    }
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
