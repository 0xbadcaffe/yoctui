use super::*;

fn dashboard() -> App {
    let mut app = App::new(32, 8192);
    app.screen = Screen::Dashboard;
    app.require_daemon = true;
    app.daemon.status = yoctui_model::ClientReplicaStatus::Current;
    app.theme = Theme::MidnightViolet;
    app.color_enabled = true;
    app.preferences.symbols = SymbolPreference::Unicode;
    app.preferences.density = yoctui_model::UiDensity::Comfortable;
    app.inspector_visible = false;
    app
}

#[test]
fn dashboard_preserves_working_panels_and_respects_display_preferences() {
    let mut app = dashboard();
    for (w, h, art) in [
        (80, 24, false),
        (100, 30, false),
        (160, 48, true),
        (240, 80, true),
    ] {
        let text = rendered_text_at(&app, w, h, literal_now());
        assert_eq!(text.contains("▄▄▄▄"), art, "{w}x{h}");
        assert!(text.contains("Overall"), "{w}x{h}");
        if art {
            for panel in [
                "Build Overview",
                "Recent Builds",
                "Quick Actions",
                "Build cache",
            ] {
                assert!(text.contains(panel), "{panel} at {w}x{h}");
            }
        }
    }
    for theme in [
        Theme::HighContrast,
        Theme::AccessibleDark,
        Theme::Monochrome,
        Theme::WhiteClassic,
    ] {
        app.theme = theme;
        assert!(!rendered_text(&app, 160, 48).contains("▄▄▄▄"));
    }
    app.theme = Theme::DarkPro;
    app.color_enabled = false;
    assert!(!rendered_text(&app, 160, 48).contains("▄▄▄▄"));
    app.color_enabled = true;
    app.preferences.symbols = SymbolPreference::Ascii;
    assert!(!rendered_text(&app, 160, 48).contains("▄▄▄▄"));
    app.preferences.symbols = SymbolPreference::Unicode;
    app.preferences.density = yoctui_model::UiDensity::Compact;
    assert!(!rendered_text(&app, 160, 48).contains("▄▄▄▄"));
}

#[test]
fn motion_free_sky_and_real_daemon_operations_survive_repaint() {
    let mut app = dashboard();
    app.reduced_motion = true;
    for id in 1..=2 {
        app.daemon.jobs.push(yoctui_model::ClientDaemonJobSummary {
            id,
            kind: yoctui_model::ClientDaemonJobKind::BitBakeBuild,
            label: format!("Build image-{id}"),
            lifecycle: yoctui_model::ClientDaemonLifecycle::Exited,
            progress_current: None,
            progress_total: None,
            exit_code: Some(0),
        });
    }
    let mut t = Terminal::new(TestBackend::new(124, 39)).unwrap();
    t.draw(|f| dashboard_render::dashboard(f, &app, f.area(), literal_now()))
        .unwrap();
    let before = t.backend().buffer().clone();
    app.animation_frame = u64::MAX;
    t.draw(|f| dashboard_render::dashboard(f, &app, f.area(), literal_now()))
        .unwrap();
    assert_eq!(&before, t.backend().buffer());
    let rows = before
        .content
        .chunks(124)
        .map(|r| r.iter().map(|c| c.symbol()).collect::<String>())
        .collect::<Vec<_>>();
    for id in 1..=2 {
        assert!(
            rows.iter()
                .any(|row| row.contains(&format!("Build image-{id}")) && row.contains("Succeeded"))
        );
    }
}

#[test]
fn gradient_track_preserves_the_measured_thumb_and_width() {
    let mut app = dashboard();
    app.build.status = BuildStatus::Running;
    for width in [0, 1, 11, 12, 48, 201] {
        for value in [0, 1, 18, 99, 100, u64::MAX] {
            let style = Style::default();
            let plain = crate::level_bar::level_bar(width, value, 100, true, style, style);
            let track = crate::level_bar::build_track(&app, width, value, 100, style);
            assert!(track.len() <= 14);
            assert_eq!(Line::from(track).to_string(), Line::from(plain).to_string());
        }
    }
}

#[test]
fn empty_task_view_distinguishes_idle_from_build_in_progress() {
    let mut app = dashboard();
    app.screen = Screen::Tasks;
    let idle = rendered_text(&app, 190, 46);
    assert!(idle.contains("No build in progress"));
    app.build.status = BuildStatus::Running;
    let running = rendered_text(&app, 190, 46);
    assert!(running.contains("No task events to display"));
    assert!(!running.contains("No build in progress"));
    assert!(!running.contains("Overall  0%"));
}

#[test]
#[ignore = "manual terminal rendering benchmark"]
fn retro_frame_cost() {
    for screen in [Screen::Dashboard, Screen::Tasks] {
        let mut app = dashboard();
        app.screen = screen;
        for (width, height) in [(80, 24), (160, 48), (240, 80)] {
            let mut t = Terminal::new(TestBackend::new(width, height)).unwrap();
            let now = literal_now();
            let mut samples = Vec::new();
            for tick in 0..81 {
                app.animation_frame = tick;
                let started = std::time::Instant::now();
                t.draw(|f| render_at(f, &app, now)).unwrap();
                if tick > 0 {
                    samples.push(started.elapsed().as_micros());
                }
            }
            samples.sort_unstable();
            println!(
                "{screen:?} {width}x{height} median={}us p95={}us",
                samples[40], samples[75]
            );
        }
    }
}
