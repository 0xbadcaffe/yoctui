use super::*;

#[test]
fn compact_resource_meters_mouse_geometry_excludes_logs_and_meters() {
    let mut app = yoctui_model::App::new(100, 4096);
    for index in 0..100 {
        let id = TaskId(format!("task-{index:03}"));
        app.tasks.insert(
            id.clone(),
            TaskInfo::active(id, format!("recipe-{index}"), "do_compile".into()),
        );
    }
    app.task_progress_scroll = 50;
    for screen in [Screen::Dashboard, Screen::Tasks] {
        app.screen = screen;
        for (width, height) in [
            (101, 39),
            (89, 44),
            (76, 36),
            (78, 26),
            (80, 19),
            (86, 42),
            (116, 56),
            (133, 42),
            (160, 42),
        ] {
            let panels = task_workspace_panel_heights(height);
            assert_eq!(panels.iter().sum::<u16>(), height);
            let area = MouseRect {
                x: 0,
                y: 2,
                width,
                height,
            };
            let summary = if screen == Screen::Dashboard { 4 } else { 2 };
            let log_width = if screen == Screen::Tasks {
                task_workspace_log_width(width, height)
            } else {
                0
            };
            let table_height = panels[0] + if log_width > 0 { panels[1] } else { 0 };
            let count = table_height - summary - 3;
            let first = area.y + summary + 2;
            for offset in 0..count {
                assert_eq!(
                    task_row_click(
                        &app,
                        area,
                        MouseInput {
                            kind: MouseKind::Down,
                            column: 1,
                            row: first + offset
                        }
                    ),
                    Some(Action::ScrollBuildTasks {
                        delta: isize::try_from(offset).unwrap()
                            - isize::try_from(count / 2).unwrap()
                    })
                );
            }
            if log_width > 0 {
                for column in [width - log_width - 1, width - log_width, width - 1] {
                    assert_eq!(
                        task_row_click(
                            &app,
                            area,
                            MouseInput {
                                kind: MouseKind::Down,
                                column,
                                row: first
                            }
                        ),
                        None,
                        "the gutter and log preview must not select a task",
                    );
                }
            }
            for row in std::iter::once(first - 1).chain(first + count..area.bottom()) {
                assert_eq!(
                    task_row_click(
                        &app,
                        area,
                        MouseInput {
                            kind: MouseKind::Down,
                            column: 1,
                            row
                        }
                    ),
                    None
                );
            }
        }
    }
    app.screen = Screen::Tasks;
    app.require_daemon = true;
    let area = MouseRect {
        x: 0,
        y: 5,
        width: 160,
        height: 28,
    };
    let click = |column, row| {
        task_row_click(
            &app,
            area,
            MouseInput {
                kind: MouseKind::Down,
                column,
                row,
            },
        )
    };
    assert_eq!(click(1, 9), None, "the offline banner shifts the first row");
    assert_eq!(
        click(159, 11),
        Some(Action::ScrollBuildTasks { delta: -6 }),
        "the shorter offline workspace stacks the log below the table",
    );
}
