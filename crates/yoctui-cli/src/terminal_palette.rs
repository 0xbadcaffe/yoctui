//! Adapt the completed frame, leaving the user's saved theme and symbols alone.
//! No terminal query on startup and no per-cell work on truecolor terminals.
use ratatui::{buffer::Buffer, style::Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Output {
    TrueColor,
    Indexed,
    Basic,
    Plain,
}

impl Output {
    pub(super) fn detect() -> Self {
        let var = |k| std::env::var(k).unwrap_or_default();
        Self::from_hints(
            &var("TERM"),
            &var("COLORTERM"),
            !var("VTE_VERSION").is_empty() || !var("WT_SESSION").is_empty(),
        )
    }

    fn from_hints(term: &str, color: &str, modern: bool) -> Self {
        if matches!(term, "dumb" | "vt100" | "vt102" | "vt220") {
            Self::Plain
        } else if term == "linux" {
            Self::Basic
        } else if color.eq_ignore_ascii_case("truecolor")
            || color == "24bit"
            || term.contains("direct")
            || term.contains("kitty")
            || term.starts_with("wezterm")
            || term.starts_with("alacritty")
            || modern && !term.starts_with("screen") && !term.starts_with("tmux")
        {
            Self::TrueColor
        } else if term.contains("256color") {
            Self::Indexed
        } else {
            Self::Basic
        }
    }

    // Override symbols for this draw only. Selecting a terminal with a
    // smaller repertoire must not overwrite the persisted Unicode choice.
    pub(super) fn draw(
        self,
        frame: &mut ratatui::Frame,
        app: &mut super::App,
        paint: fn(&mut ratatui::Frame, &super::App),
    ) {
        let symbols = app.preferences.symbols;
        if matches!(self, Self::Plain | Self::Basic) {
            app.preferences.symbols = yoctui_model::SymbolPreference::Ascii;
        }
        paint(frame, app);
        app.preferences.symbols = symbols;
        self.apply(frame.buffer_mut());
    }

    fn apply(self, buffer: &mut Buffer) {
        match self {
            Self::TrueColor => return,
            Self::Indexed => return map_colors(buffer, indexed),
            Self::Basic => map_colors(buffer, basic),
            Self::Plain => (),
        }
        for cell in &mut buffer.content {
            if self == Self::Plain {
                cell.fg = Color::Reset;
                cell.bg = Color::Reset;
            }
            if cell.symbol().is_ascii() {
                continue;
            }
            let replacement = match cell.symbol() {
                "╭" | "╮" | "╰" | "╯" | "┌" | "┐" | "└" | "┘" | "╔" | "╗" | "╚" | "╝" | "┼"
                | "├" | "┤" | "┬" | "┴" => "+",
                "│" | "║" | "▌" => "|",
                "─" | "—" | "–" => "-",
                "━" | "═" => "=",
                "←" | "◀" => "<",
                "→" | "▸" | "▶" | "❯" => ">",
                "▾" | "↓" => "v",
                "↑" => "^",
                "✓" => "Y",
                "✕" | "×" => "x",
                "…" | "·" => ".",
                "█" | "●" => "#",
                "╴" => "-",
                "Ⅱ" => "|",
                "◆" | "◇" => "*",
                "░" | "▒" | "▓" => "#",
                _ => continue,
            };
            cell.set_symbol(replacement);
        }
    }
}

fn map_colors(buffer: &mut Buffer, convert: impl Fn(u8, u8, u8) -> Color) {
    for cell in &mut buffer.content {
        let Color::Rgb(r, g, b) = cell.bg else {
            if let Color::Rgb(r, g, b) = cell.fg {
                cell.fg = convert(r, g, b);
            }
            continue;
        };
        cell.bg = convert(r, g, b);
        if let Color::Rgb(fr, fg, fb) = cell.fg {
            cell.fg = convert(fr, fg, fb);
            // Preserve intentional solid pixels. Use contrast only for text
            // that collapsed into its background during palette reduction.
            if cell.fg == cell.bg
                && (fr, fg, fb) != (r, g, b)
                && !matches!(cell.symbol(), " " | "▄" | "▀" | "█")
            {
                cell.fg = if g > 135 { Color::Black } else { Color::White };
            }
        }
    }
}

fn indexed(r: u8, g: u8, b: u8) -> Color {
    if r.max(g).max(b) < 48 || (r.max(g).max(b) < 85 && r.min(g).min(b) > 30) {
        return Color::Indexed(if g < 4 { 16 } else { 232 + (g - 3) / 10 });
    }
    if r.max(g).max(b) - r.min(g).min(b) < 10 {
        // The xterm grey ramp runs from 8 to 238 in increments of ten.
        return Color::Indexed(match g {
            0..=3 => 16,
            247..=255 => 231,
            _ => 232 + ((g - 3) / 10).min(23),
        });
    }
    let cube = |n: u8| match n {
        0..=47 => 0,
        48..=114 => 1,
        115..=154 => 2,
        155..=194 => 3,
        195..=234 => 4,
        _ => 5,
    };
    Color::Indexed(16 + 36 * cube(r) + 6 * cube(g) + cube(b))
}

fn basic(r: u8, g: u8, b: u8) -> Color {
    let peak = r.max(g).max(b);
    if peak < 70 {
        return Color::Black;
    }
    let cut = (u16::from(peak) * 3 / 4) as u8;
    match (r >= cut, g >= cut, b >= cut) {
        (true, false, false) => Color::Red,
        (false, true, false) => Color::Green,
        (false, false, true) => Color::Blue,
        (true, true, false) => Color::Yellow,
        (false, true, true) => Color::Cyan,
        (true, false, true) => Color::Magenta,
        _ if peak < 140 => Color::DarkGray,
        _ => Color::White,
    }
}

#[cfg(test)]
#[path = "tests/terminal_palette.rs"]
mod tests;
