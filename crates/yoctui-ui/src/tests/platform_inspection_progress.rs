use super::*;
use ratatui::{Terminal, backend::TestBackend};
use yoctui_model::PlatformInspectionStage as Stage;

fn render_platform(screen: Screen, inventory: PlatformInventoryState) -> String {
    let mut app = App::new(32, 1024);
    app.screen = screen;
    app.preferences.symbols = SymbolPreference::Ascii;
    let workbench = PlatformWorkbench {
        inventory,
        ..PlatformWorkbench::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(62, 14)).unwrap();
    terminal
        .draw(|frame| platform_workspace(frame, &app, &workbench, frame.area(), "Platform"))
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content
        .chunks(62)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn kernel_and_firmware_show_only_completed_inspection_steps() {
    for screen in [Screen::Kernel, Screen::Firmware] {
        let waiting = render_platform(screen, PlatformInventoryState::Loading(Stage::Waiting));
        assert!(waiting.contains("0/6 steps complete"));
        assert!(waiting.contains("Waiting for metadata access"));
        assert!(!waiting.contains("###"));

        let resolving = render_platform(
            screen,
            PlatformInventoryState::Loading(Stage::ResolveProvider),
        );
        assert!(resolving.contains("2/6 steps complete"));
        assert!(resolving.contains("Resolving the provider recipe"));
        assert!(resolving.contains("###"));
    }
}

#[test]
fn a_failed_platform_inspection_shows_why_and_how_to_retry() {
    let failed = render_platform(
        Screen::Firmware,
        PlatformInventoryState::Failed(
            "Timed out after 120 seconds. Last step: Resolving the provider recipe.".into(),
        ),
    );
    assert!(failed.contains("Press r to retry"));
    let message = failed
        .lines()
        .map(|line| line.trim_matches(|c: char| c.is_whitespace() || c == '│'))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        message.contains("Resolving the provider recipe."),
        "{failed}"
    );
    assert!(!failed.contains("steps complete"));
}
