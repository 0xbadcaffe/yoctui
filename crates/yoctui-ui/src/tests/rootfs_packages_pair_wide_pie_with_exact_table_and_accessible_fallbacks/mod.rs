//! Regression tests grouped around ux_rootfs_packages_pair_wide_pie_with_exact_table_and_accessible_fallbacks.

include!("01_ux_rootfs_packages_pair_wide_pie_with_exact_table_and_accessible_fallbac.rs");

include!("02_sdk_workflow_renders_all_dialogs_at_responsive_boundaries.rs");

#[test]
fn rootfs_light_sweep_keeps_the_slice_mask_and_honors_reduced_motion() {
    let mut app = ux_rootfs_ui_app();
    app.images_view = ImagesView::RootfsPackages;
    app.reduced_motion = false;
    let capture = |app: &App| {
        let mut term = Terminal::new(TestBackend::new(200, 60)).unwrap();
        term.draw(|frame| render(frame, app)).unwrap();
        let buf = term.backend().buffer();
        buf.content
            .iter()
            .enumerate()
            .filter(|(_, cell)| {
                cell.symbol()
                    .chars()
                    .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
            })
            .map(|(i, cell)| ((i, cell.symbol().to_string()), cell.fg))
            .collect::<Vec<_>>()
    };
    assert!(rendered_text(&app, 200, 60).contains("Share"));
    let resting = capture(&app);
    app.rootfs_pie_frames = 2;
    let moving = capture(&app);
    assert_ne!(resting, moving);
    assert!(resting.iter().map(|p| &p.0).eq(moving.iter().map(|p| &p.0)));
    app.reduced_motion = true;
    assert_eq!(resting, capture(&app));
}
