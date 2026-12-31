use super::*;

#[test]
fn image_picker_selects_an_image_then_requires_build_confirmation() {
    let mut app = App::new(10, 1_000);
    let _ = update(
        &mut app,
        Action::OpenImagePicker(vec!["core-image-base".into(), "core-image-minimal".into()]),
    );
    let _ = update(&mut app, Action::SelectImage { delta: 1 });
    let _ = update(&mut app, Action::ConfirmImagePicker);
    assert_eq!(app.build.target.as_deref(), Some("core-image-minimal"));
    let _ = update(&mut app, Action::BeginCurrentImageBuild);
    assert_eq!(
        app.active_dialog(),
        Some(&Dialog::RecipeTaskConfirmation(BuildRequest {
            targets: vec!["core-image-minimal".into()],
            task: None,
            force: false,
        }))
    );
}

#[test]
fn build_image_chooses_a_recipe_in_place_before_showing_options() {
    let mut app = App::new(10, 1_000);
    app.workspace.recipes = vec![
        Recipe {
            name: "core-image-base".into(),
            file: Some("/layers/core-image-base.bb".into()),
            ..Recipe::default()
        },
        Recipe {
            name: "core-image-minimal".into(),
            file: Some("/layers/core-image-minimal.bb".into()),
            ..Recipe::default()
        },
    ];

    let _ = update(&mut app, Action::OpenBuildOptions);
    assert!(matches!(app.active_dialog(), Some(Dialog::ImagePicker(_))));
    let _ = update(&mut app, Action::SelectImage { delta: 1 });
    let _ = update(&mut app, Action::ConfirmImagePicker);

    assert_eq!(app.build.target.as_deref(), Some("core-image-minimal"));
    assert!(matches!(app.active_dialog(), Some(Dialog::BuildOptions)));
}

#[test]
fn recipe_operations_choose_their_recipe_without_leaving_the_current_flow() {
    let mut app = App::new(10, 1_000);
    app.workspace.recipes = vec![
        Recipe {
            name: "busybox".into(),
            file: Some("/layers/busybox.bb".into()),
            ..Recipe::default()
        },
        Recipe {
            name: "systemd".into(),
            file: Some("/layers/systemd.bb".into()),
            ..Recipe::default()
        },
    ];
    app.screen = Screen::Dependencies;

    let _ = update(&mut app, Action::RefreshDependencyGraph);
    assert!(matches!(
        app.active_dialog(),
        Some(Dialog::RecipePicker(RecipePicker {
            purpose: RecipePickerPurpose::Dependencies,
            ..
        }))
    ));
    let _ = update(&mut app, Action::SelectRecipePicker { delta: 1 });
    assert_eq!(
        update(&mut app, Action::ConfirmRecipePicker),
        Some(Effect::GetDependencies("systemd".into()))
    );
    assert!(app.active_dialog().is_none());
    assert_eq!(app.screen, Screen::Dependencies);

    app.screen = Screen::Dashboard;
    let _ = update(&mut app, Action::BeginSelectedRecipeBuild);
    assert!(matches!(
        app.active_dialog(),
        Some(Dialog::RecipePicker(RecipePicker {
            purpose: RecipePickerPurpose::Build,
            ..
        }))
    ));
    let _ = update(&mut app, Action::ConfirmRecipePicker);
    assert!(matches!(
        app.active_dialog(),
        Some(Dialog::RecipeTaskConfirmation(BuildRequest { targets, .. }))
            if targets == &vec!["systemd".to_owned()]
    ));
}

#[test]
fn empty_image_picker_distinguishes_pending_failed_and_finished_scans() {
    let mut app = App::new(10, 1000);
    for status in [
        ClientMetadataStatus::Connecting,
        ClientMetadataStatus::Loading,
    ] {
        app.daemon.metadata = status;
        let _ = update(&mut app, Action::OpenImagePicker(vec![]));
        assert!(app.notification.is_none());
        assert!(app.active_dialog().is_none());
    }
    app.daemon.metadata = ClientMetadataStatus::Failed("parse failed".into());
    let _ = update(&mut app, Action::OpenImagePicker(vec![]));
    assert!(
        app.notification
            .as_deref()
            .unwrap()
            .contains("parse failed")
    );
    app.daemon.metadata = ClientMetadataStatus::Ready;
    let _ = update(&mut app, Action::OpenImagePicker(vec![]));
    assert!(
        app.notification
            .as_deref()
            .unwrap()
            .contains("No image recipes")
    );
}

#[test]
fn image_scan_waits_for_initial_machine_without_consuming_a_generation() {
    let mut app = App::new(10, 1000);
    app.daemon.metadata = ClientMetadataStatus::Connecting;
    assert!(app.waiting_for_image_machine());
    assert!(update(&mut app, Action::BeginImageArtifactInventory).is_none());
    assert!(app.notification.is_none());
    assert_eq!(app.image_artifact_request_generation, 0);
    app.daemon.metadata = ClientMetadataStatus::Ready;
    assert!(!app.waiting_for_image_machine());
    assert!(update(&mut app, Action::RefreshImageArtifactInventory).is_none());
    assert!(app.notification.take().unwrap().contains("MACHINE"));
    app.workspace
        .variables
        .insert("MACHINE".into(), "qemux86-64".into());
    assert!(
        matches!(update(&mut app, Action::RefreshImageArtifactInventory),
        Some(Effect::GetImageArtifacts(request)) if request.generation == 1 && request.machine == "qemux86-64")
    );
}
