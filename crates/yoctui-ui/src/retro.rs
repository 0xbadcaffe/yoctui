//! Small, terminal-native decorations. No private-use glyphs, attached assets
//! or additional timers. Leave low-density and accessibility layouts alone.
use super::*;

pub(super) fn enabled(app: &App) -> bool {
    app.color_enabled
        && app.preferences.symbols == SymbolPreference::Unicode
        && app.preferences.density == yoctui_model::UiDensity::Comfortable
        && matches!(
            app.theme,
            Theme::DarkPro | Theme::MidnightViolet | Theme::VscodeDark
        )
}

pub(super) fn spectrum(p: ThemePalette) -> [Color; 5] {
    [p.informational, p.accent, p.error, p.warning, p.success]
}

pub(super) fn stripes(frame: &mut Frame, x: u16, y: u16, p: ThemePalette) {
    for (n, tone) in spectrum(p).into_iter().enumerate() {
        frame.buffer_mut().set_string(
            x + n as u16 * 2,
            y,
            "//",
            Style::default().fg(tone).add_modifier(Modifier::BOLD),
        );
    }
}

// Pixel pairs encode the top and bottom of a cell. Leave transparent pixels
// on the underlying surface so this works on all three dark palettes.
const CRT: [&str; 20] = [
    "     +===================+        ",
    "    /WWWWWWWWWWWWWWWWWWWWP        ",
    "    |W##################WP        ",
    "    |W#BBBBBBBBBBBBBBBB#WP        ",
    "    |W#BCCCCCCCCCCCCCCB#WP        ",
    "    |W#BCBBBBBBBBBBBBCB#WP        ",
    "    |W#BCBBGBBBBBBBBBCB#WP     +  ",
    "    |W#BCBBBGBBBBBBBBCB#WP    /|  ",
    "    |W#BCBBGBB____BBBCB#WP    |   ",
    "    |W#BCCCCCCCCCCCCCCB#WP    |   ",
    "    |W##################WP    |   ",
    "    |WWWWWWWWWWWWWCPPYGGWP    |   ",
    "    +PPPPPPPPPPPPPPPPPPPPP    |   ",
    "       /PPPPPPPPPPPPPP/       |   ",
    "   +WWWWWWWWWWWWWWWWWWWWW+  +WW+  ",
    "  /W#P#P#P#P#P#P#P#P#P#P#W  W|WP  ",
    " /W#P#P#P#P#P#P#P#P#P#P#P#W W|WP  ",
    "/W##PP##############PP#####W+PP+  ",
    "+==========================+      ",
    "                                  ",
];

pub(super) fn empty_console(frame: &mut Frame, app: &App, area: Rect) -> u16 {
    let middle = area.y + (area.height - 1) / 2;
    if !enabled(app) || area.height < 16 || area.width < 56 {
        return middle;
    }
    let p = ThemePalette::for_app(app);
    let left = area.x + (area.width - 34) / 2;
    let top = middle - 6;
    let ink = |byte| match byte {
        b'W' | b'=' | b'+' => p.primary_foreground,
        b'P' | b'/' | b'|' => p.accent,
        b'C' => p.informational,
        b'G' | b'_' => p.success,
        b'Y' => p.warning,
        b'B' => p.background,
        _ => p.inactive_border,
    };
    for (j, rows) in CRT.chunks_exact(2).enumerate() {
        for (i, (high, low)) in rows[0].bytes().zip(rows[1].bytes()).enumerate() {
            let cell = &mut frame.buffer_mut()[(left + i as u16, top + j as u16)];
            match (high, low) {
                (b' ', b' ') => continue,
                (b' ', _) => {
                    cell.set_symbol("▄").set_fg(ink(low));
                }
                (_, b' ') => {
                    cell.set_symbol("▀").set_fg(ink(high));
                }
                _ => {
                    cell.set_symbol("▄").set_fg(ink(low)).set_bg(ink(high));
                }
            }
        }
    }
    for (x, y, c) in [
        (-6, 2, p.informational),
        (-11, 6, p.accent),
        (38, 5, p.warning),
        (35, 1, p.success),
    ] {
        frame.buffer_mut()[(left.saturating_add_signed(x), top + y)]
            .set_symbol("+")
            .set_fg(c);
    }
    middle + 5
}

/// Draw the splash in a bounded 80-column region. All decoration sits
/// outside the version, logo and connection text.
pub(super) fn boot_card(frame: &mut Frame, app: &App, content: Rect) {
    if !enabled(app) || frame.area().width < 80 || frame.area().height < 21 {
        return;
    }
    let p = ThemePalette::for_app(app);
    let card = Rect::new(
        content.x - 2,
        content.y - 2,
        content.width + 4,
        content.height + 4,
    );
    let borders = Block::bordered()
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(p.focused_border))
        .style(p.navigation_surface());
    frame.render_widget(borders, card);
    for y in card.y + 1..card.bottom() - 1 {
        let offset = y - card.y;
        for (x, right) in [(card.x + 1, false), (card.right() - 11, true)] {
            let color = if offset.is_multiple_of(3) {
                p.accent
            } else {
                p.inactive_border
            };
            frame.buffer_mut().set_string(
                x,
                y,
                match (offset.is_multiple_of(3), right) {
                    (true, false) => "━━━━●",
                    (true, true) => "     ●━━━━",
                    (false, false) => "──",
                    (false, true) => "        ──",
                },
                Style::default().fg(color),
            );
        }
    }
    stripes(frame, card.x + 3, card.y, p);
    stripes(frame, card.right() - 13, card.bottom() - 1, p);
}
