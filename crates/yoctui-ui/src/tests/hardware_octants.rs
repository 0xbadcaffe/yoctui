use super::*;

#[test]
fn hardware_octants_keep_a_thin_stroke_inside_a_terminal_cell() {
    let mut cell = ratatui::buffer::Cell::default();
    let paper = HardwareRgb {
        red: 255,
        green: 255,
        blue: 255,
    };
    let ink = HardwareRgb {
        red: 0,
        green: 0,
        blue: 0,
    };
    let mut pixels = [Some(paper); 8];
    pixels[2] = Some(ink);
    paint_octants(&mut cell, pixels);
    assert_eq!(cell.symbol(), "\u{1cd00}");
    assert_eq!(cell.fg, Color::Rgb(0, 0, 0));
    assert_eq!(cell.bg, Color::Rgb(255, 255, 255));

    pixels[0] = Some(ink);
    paint_octants(&mut cell, pixels);
    assert_eq!(cell.symbol(), "▘");
}
