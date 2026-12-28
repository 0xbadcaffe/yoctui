use super::*;
use ratatui::layout::Rect;
#[test]
fn environment_hints_respect_mux_and_console_capabilities() {
    for (term, color, modern, expected) in [
        ("xterm-256color", "truecolor", false, Output::TrueColor),
        ("xterm-256color", "", true, Output::TrueColor),
        ("xterm-256color", "", false, Output::Indexed),
        ("screen-256color", "", true, Output::Indexed),
        ("tmux-256color", "24bit", false, Output::TrueColor),
        ("linux", "truecolor", true, Output::Basic),
        ("vt100", "", true, Output::Plain),
        ("dumb", "", false, Output::Plain),
    ] {
        assert_eq!(Output::from_hints(term, color, modern), expected);
    }
}

#[test]
fn color_mapping_keeps_labels_visible_and_pixels_solid() {
    for g in 0..=255 {
        assert!(matches!(indexed(g, g, g), Color::Indexed(16..=255)));
    }
    for mode in [Output::Indexed, Output::Basic] {
        let mut b = Buffer::empty(Rect::new(0, 0, 3, 1));
        for cell in &mut b.content {
            cell.set_fg(Color::Rgb(12, 11, 30))
                .set_bg(Color::Rgb(10, 12, 31));
        }
        b[(0, 0)].set_symbol("Z");
        b[(1, 0)].set_symbol("▄");
        b[(2, 0)].set_symbol("ø");
        mode.apply(&mut b);
        assert_ne!(b[(0, 0)].fg, b[(0, 0)].bg);
        assert_eq!(b[(1, 0)].fg, b[(1, 0)].bg);
        assert_eq!(b[(2, 0)].symbol(), "ø");
        assert!(
            !b.content
                .iter()
                .any(|c| matches!(c.fg, Color::Rgb(..)) || matches!(c.bg, Color::Rgb(..)))
        );
    }
}

#[test]
fn plain_terminal_chrome_preserves_the_saved_symbol_preference() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut app = crate::App::new(16, 4096);
    app.preferences.symbols = yoctui_model::SymbolPreference::Unicode;
    app.color_enabled = false;
    let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
    for paint in [yoctui_ui::render_startup, yoctui_ui::render] {
        t.draw(|f| Output::Plain.draw(f, &mut app, paint)).unwrap();
        assert_eq!(
            app.preferences.symbols,
            yoctui_model::SymbolPreference::Unicode
        );
        for c in &t.backend().buffer().content {
            assert!(
                c.symbol().is_ascii(),
                "non-ASCII decoration: {}",
                c.symbol()
            );
            assert_eq!((c.fg, c.bg), (Color::Reset, Color::Reset));
        }
    }
}
