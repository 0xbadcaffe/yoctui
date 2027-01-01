use super::*;
use yoctui_model::OperationProgress;

#[test]
fn operation_tracks_distinguish_known_steps_from_a_reduced_motion_pulse() {
    let mut app = App::new(8, 1024);
    let render = |app: &App, units| {
        let operation = OperationProgress {
            label: "Kernel inspection".into(),
            screen: Screen::Kernel,
            stage: "Working",
            units,
        };
        let line = crate::operation_progress_render::progress_line(
            app,
            &operation,
            " F10",
            34,
            &ThemePalette::for_app(app),
        );
        assert!(line.width() <= 34);
        line.to_string()
    };
    assert!(render(&app, Some((0, 6))).ends_with("[░░░░░░░░] 0/6 F10"));
    assert!(render(&app, Some((3, 6))).ends_with("[▇▇▇▓░░░░] 3/6 F10"));
    assert!(render(&app, Some((6, 6))).ends_with("[▇▇▇▓▇▇▇▓] 6/6 F10"));
    app.reduced_motion = true;
    app.animation_frame = 4;
    assert!(render(&app, None).ends_with("[▓█▓░░░░░] Working F10"));
    app.reduced_motion = false;
    assert!(render(&app, None).ends_with("[░░░░▓█▓░] Working F10"));
    app.preferences.symbols = SymbolPreference::Ascii;
    assert!(render(&app, Some((3, 6))).ends_with("[####----] 3/6 F10"));
    assert!(render(&app, None).ends_with("[----###-] Working F10"));
}

#[test]
fn only_a_complete_sample_fills_the_entire_track() {
    for unicode in [true, false] {
        for width in [0, 1, 2, 8, 40, 160, 240] {
            for (value, total) in [(0, 0), (0, 1), (1, 6), (u64::MAX - 1, u64::MAX), (6, 6)] {
                let line = Line::from(crate::level_bar::level_bar(
                    width,
                    value,
                    total,
                    unicode,
                    Style::default(),
                    Style::default(),
                ));
                assert_eq!(line.width(), usize::from(width));
                let text = line.to_string();
                if !unicode {
                    assert!(text.is_ascii());
                }
                if width > 0 {
                    assert_eq!(
                        text.contains(crate::level_bar::empty(unicode)),
                        total == 0 || value < total
                    );
                }
            }
        }
    }
}
