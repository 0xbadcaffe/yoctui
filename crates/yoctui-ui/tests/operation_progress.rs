use ratatui::{Terminal, backend::TestBackend};
use std::time::UNIX_EPOCH;
use yoctui_model::{
    App, FocusTarget, OperationNotice, OperationOutcome, OperationProgress, Screen,
};

#[test]
fn background_bar_results_and_operation_list_render_at_minimum_size() {
    let mut app = App::new(16, 8_192);
    app.screen = Screen::Dashboard;
    app.operation_display.active = vec![
        OperationProgress {
            label: "Kernel inspection".into(),
            screen: Screen::Kernel,
            stage: "Locate artifacts",
            units: Some((4, 6)),
        },
        OperationProgress {
            label: "Read task log".into(),
            screen: Screen::Errors,
            stage: "Working",
            units: None,
        },
    ];
    let result = OperationNotice {
        label: "Compare files".into(),
        outcome: OperationOutcome::Failed("permission denied".into()),
    };
    app.operation_display.notice = Some(result.clone());
    app.operation_display.recent.push_front(result);
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let screen = |terminal: &mut Terminal<TestBackend>, app: &App| {
        terminal
            .draw(|frame| yoctui_ui::render_at(frame, app, UNIX_EPOCH))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(80)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    };

    let text = screen(&mut terminal, &app);
    assert!(text.contains("4/6 +1 F10"), "{text}");
    assert!(
        text.contains("Operation failed") && text.contains("permission denied"),
        "{text}"
    );

    app.screen = Screen::DiffTool;
    app.focus = FocusTarget::Workspace;
    app.file_diff.error = Some("Mark one file on each side with Space".into());
    let text = screen(&mut terminal, &app);
    assert!(
        text.contains("Mark one file on each side with Space"),
        "{text}"
    );
    assert!(
        text.contains("Operation failed") && text.contains("F5 compare"),
        "{text}"
    );

    app.operation_display.list_open = true;
    let text = screen(&mut terminal, &app);
    assert!(
        text.contains("Kernel inspection") && text.contains("4/6"),
        "{text}"
    );
    assert!(
        text.contains("Read task log") && text.contains("Working"),
        "{text}"
    );
    assert!(
        text.contains("Compare files") && text.contains("permission denied"),
        "{text}"
    );
}
