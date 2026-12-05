//! Typed screen-to-workspace routing.

use super::*;

pub(super) fn workspace(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    terminal_width: u16,
    now: SystemTime,
    task_rows: Option<&[TaskRowRef<'_>]>,
) {
    let palette = ThemePalette::for_app(app);
    frame.render_widget(Block::default().style(palette.surface()), area);
    let area = if let Some(notice) = app.offline_notice() {
        let rows = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).split(area);
        frame.render_widget(
            Paragraph::new(notice)
                .wrap(Wrap { trim: true })
                .style(palette.title_strip().fg(palette.warning)),
            rows[0],
        );
        rows[1]
    } else {
        area
    };
    match app.screen {
        Screen::Dashboard => dashboard_render::dashboard(frame, app, area, now),
        Screen::Insights => overview_workspace(frame, app, area, now),
        Screen::Tasks => tasks_workspace(frame, app, area, now, task_rows.unwrap_or_default()),
        Screen::BuildHistory => build_history(frame, app, area, now),
        Screen::Dependencies => dependencies(frame, app, area),
        Screen::Signatures => signature_records(frame, app, area),
        Screen::LayerRelationships => layer_relationships(frame, app, area),
        Screen::Logs => logs(frame, app, area),
        Screen::Errors => errors(frame, app, area),
        Screen::Recipes => recipes(frame, app, area),
        Screen::Devtool => devtool_workspace(frame, app, area),
        Screen::BuildPerformance => build_performance_render::workspace(frame, app, area),
        Screen::Workbench => workbench_render::workspace(frame, app, area),
        Screen::Packages => packages_workspace(frame, app, area),
        Screen::Images => images_workspace(frame, app, area),
        Screen::Hardware => hardware_render::hardware_workspace(frame, app, area),
        Screen::Kernel if app.platform_menuconfig_visible() => {
            terminal_sessions_workspace(frame, app, area)
        }
        Screen::Kernel if app.kernel_debug.visible => {
            crate::kernel_debug_render::workspace(frame, app, area)
        }
        Screen::Kernel => platform_workspace(frame, app, &app.kernel, area, "Kernel"),
        Screen::Firmware if app.platform_menuconfig_visible() => {
            terminal_sessions_workspace(frame, app, area)
        }
        Screen::Firmware => platform_workspace(frame, app, &app.firmware, area, "U-Boot / BIOS"),
        Screen::Sdk => sdk_workspace(frame, app, area),
        Screen::Testing => testing_workspace(frame, app, area),
        Screen::Security => security_workspace(frame, app, area),
        Screen::Qa => qa_workspace(frame, app, area),
        Screen::Layers => {
            if let Some(browser) = app.layer_browser.as_ref() {
                layer_browser(frame, app, browser, area)
            } else {
                layers(frame, app, area)
            }
        }
        Screen::Configuration => config(frame, app, area),
        Screen::Bbmask => bbmask(frame, app, area),
        Screen::RawMode => raw_mode_workspace(frame, app, area, terminal_width),
        Screen::TerminalSessions => terminal_sessions_workspace(frame, app, area),
        Screen::Maintenance => maintenance_workspace(frame, app, area),
        Screen::Compatibility => compatibility_workspace(frame, app, area),
        Screen::Daemons => daemon_manager_render::daemon_manager_workspace(frame, app, area),
        Screen::Help => help(frame, app, area),
        Screen::DiffTool => file_diff_render::workspace(frame, app, area),
        Screen::Settings => settings_workspace(frame, app, area),
        Screen::BuildEnvironment => build_environment_workspace(frame, app, area),
    }
}
