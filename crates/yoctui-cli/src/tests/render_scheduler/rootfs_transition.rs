use super::*;

#[test]
fn rootfs_transition_has_a_short_bounded_budget_only_while_visible() {
    let mut app = App::new(16, 4096);
    app.screen = Screen::Images;
    app.images_view = yoctui_model::ImagesView::RootfsPackages;
    app.rootfs_pie_frames = 6;
    let fast = animation_interval(&app);
    assert!(fast < ORDINARY_FRAME_INTERVAL);
    assert_eq!(foreground_frame_interval(&app), fast);
    assert_eq!(terminal_event_wait(&app, ORDINARY_FRAME_INTERVAL), fast);
    app.animation_speed = yoctui_model::AnimationSpeed::Slow;
    assert!(animation_interval(&app) > fast);
    app.reduced_motion = true;
    assert_eq!(animation_interval(&app), ORDINARY_FRAME_INTERVAL);
    app.reduced_motion = false;
    app.screen = Screen::Dashboard;
    assert_eq!(animation_interval(&app), ORDINARY_FRAME_INTERVAL);
    app.screen = Screen::Images;
    app.build.status = BuildStatus::Running;
    app.host_telemetry.cpu_utilization_percent = Some(99);
    assert_eq!(animation_interval(&app), SATURATED_FRAME_INTERVAL);
    app.host_telemetry.cpu_utilization_percent = Some(0);
    app.rootfs_pie_frames = 0;
    assert_eq!(animation_interval(&app), ORDINARY_FRAME_INTERVAL);
}
