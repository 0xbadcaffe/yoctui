use super::*;
use yoctui_model::*;

fn verify_field(app: &App, label: &str, payload: &str) {
    let original = focused_text_copy(app).unwrap_or_else(|| panic!("{label}: missing copy route"));
    for source in [
        TextAreaPasteSource::Clipboard,
        TextAreaPasteSource::BracketedPaste,
    ] {
        let mut app = app.clone();
        let actions = text_paste_actions(&app, payload.into(), source)
            .unwrap_or_else(|error| panic!("{label}: {error}"))
            .unwrap_or_else(|| panic!("{label}: missing paste route"));
        assert!(!actions.is_empty(), "{label}");
        for action in actions {
            assert_eq!(
                update(&mut app, action),
                None,
                "{label}: paste submitted an operation"
            );
        }
        assert_eq!(
            focused_text_copy(&app).as_deref(),
            Some(format!("{original}{payload}").as_str()),
            "{label}"
        );
        assert!(
            text_paste_actions(&app, "x\ny".into(), source).is_err(),
            "{label}"
        );
    }
}

fn dialog_field(dialog: Dialog, label: &str, payload: &str) {
    let mut app = App::new(32, 4096);
    if matches!(dialog, Dialog::KernelDebug(_)) {
        app.screen = Screen::Kernel;
    }
    app.focus = FocusTarget::Dialog;
    app.dialogs.push_back(dialog);
    verify_field(&app, label, payload);
}

fn example_image() -> ImageArtifactIdentity {
    ImageArtifactIdentity {
        machine: "qemux86-64".into(),
        image: "core-image-minimal".into(),
        path: "/deploy/image.ext4".into(),
    }
}

#[test]
fn copy_paste_test_sdk_devtool_and_utility_forms() {
    for (field, payload) in [
        (TestLaunchField::Selector, "test_cpu"),
        (TestLaunchField::Parallelism, "2"),
    ] {
        let mut dialog = TestLaunchDialog::new(TestLaunchDraft::new(
            TestFamily::OeSelftest,
            "qemux86-64".into(),
            "poky".into(),
            "core-image-minimal".into(),
        ));
        dialog.selected_field = Some(field);
        dialog.activate();
        dialog_field(Dialog::TestLaunch(dialog), "test launch", payload);
    }
    dialog_field(
        Dialog::TestResultImport(TestResultImportDialog::default()),
        "result import",
        "/tmp/成果",
    );
    dialog_field(
        Dialog::TestJunitExport(TestJunitExportDialog::new(TestResultIdentity {
            path: "/tmp/results.json".into(),
            byte_size: 1,
            modified_at: std::time::UNIX_EPOCH,
            fingerprint: String::new(),
        })),
        "JUnit destination",
        "/tmp/results.xml",
    );
    dialog_field(
        Dialog::SdkPublish(SdkPublishDraft::default()),
        "SDK publish",
        "/tmp/sdk dir",
    );
    for field in [
        SdkNativeField::Workspace,
        SdkNativeField::Recipe,
        SdkNativeField::Tool,
        SdkNativeField::Arguments,
    ] {
        let mut dialog = SdkNativeDialog::new(SdkNativeDraft::default());
        dialog.editing = true;
        dialog.selected_field = field;
        dialog_field(
            Dialog::SdkNative(dialog),
            &format!("SDK Native {field:?}"),
            "foo",
        );
    }
    let recipe = RecipeIdentity {
        name: "fixture".into(),
        file: "/tmp/fixture.bb".into(),
    };
    dialog_field(
        Dialog::DevtoolDeploy(DevtoolDeployDraft {
            identity: recipe.clone(),
            target: String::new(),
        }),
        "devtool deploy",
        "root@127.0.0.1",
    );
    dialog_field(
        Dialog::DevtoolUndeploy(DevtoolUndeployDraft {
            identity: recipe,
            target: String::new(),
        }),
        "devtool undeploy",
        "root@127.0.0.1",
    );
    let mut utility = YoctoUtilityDialog::new(YoctoUtilityCommand::LayersAddLayer);
    utility.selected_field = utility
        .fields()
        .iter()
        .position(|(_, _, kind)| *kind == YoctoUtilityFieldKind::Text)
        .unwrap();
    dialog_field(
        Dialog::YoctoUtility(utility),
        "Yocto utility",
        "/tmp/meta-foo",
    );
}

#[test]
fn copy_paste_qemu_ssh_and_wic_text_fields() {
    for (field, payload) in [
        (QemuLaunchField::Kernel, "/tmp/猫 kernel"),
        (QemuLaunchField::Rootfs, "/tmp/rootfs.ext4"),
        (QemuLaunchField::Memory, "512"),
        (QemuLaunchField::ExtraArguments, " -s"),
    ] {
        let mut dialog = QemuLaunchDialog::new(QemuLaunchDraft {
            machine: "qemux86-64".into(),
            image: example_image(),
            artifact_kind: ImageArtifactKind::RootFilesystem,
            kernel: String::new(),
            rootfs: String::new(),
            memory_mib: String::new(),
            networking: QemuNetworkingMode::Slirp,
            display: QemuDisplayMode::Nographic,
            serial: QemuSerialMode::Stdio,
            extra_arguments: String::new(),
        });
        dialog.editing = true;
        dialog.selected_field = field;
        dialog_field(
            Dialog::QemuLaunch(dialog),
            &format!("QEMU {field:?}"),
            payload,
        );
    }
    for (field, payload) in [
        (ImageConsoleField::Memory, "5"),
        (ImageConsoleField::Host, ".example"),
        (ImageConsoleField::User, "user"),
        (ImageConsoleField::Port, "3"),
        (ImageConsoleField::IdentityFile, "/tmp/identity"),
    ] {
        let mut dialog = ImageConsoleDialog::new(ImageConsoleDraft::for_artifact(
            example_image(),
            ImageArtifactKind::RootFilesystem,
        ));
        if field != ImageConsoleField::Memory {
            dialog.draft.mode = ImageConsoleMode::Ssh;
        }
        dialog.selected_field = field;
        dialog_field(
            Dialog::ImageConsole(dialog),
            &format!("image console {field:?}"),
            payload,
        );
    }
    let mut dialog = WicCreateDialog::new(WicCreateDraft {
        machine: "qemux86-64".into(),
        image: "core-image-minimal".into(),
        kickstart: WicKickstartIdentity {
            name: "directdisk".into(),
            path: None,
        },
        output_directory: String::new(),
        generate_bmap: false,
        compression: WicCompression::None,
    });
    dialog.editing = true;
    dialog.selected_field = WicCreateField::OutputDirectory;
    dialog_field(
        Dialog::WicCreate(dialog),
        "Wic output directory",
        "/tmp/wic out",
    );
    dialog_field(
        Dialog::WicWritePhrase(WicWritePhraseDialog {
            request: WicDeviceInventoryRequest {
                generation: 1,
                image: WicOutputIdentity {
                    path: "/build/fixture.wic".into(),
                    size_bytes: 1,
                    modified_unix_seconds: 0,
                },
            },
            device: WicDeviceIdentity {
                path: "/dev/fixture".into(),
                major_minor: "1:1".into(),
                size_bytes: 10,
                model: None,
                serial: None,
                transport: None,
            },
            input: String::new(),
            validation_error: None,
        }),
        "Wic confirmation draft",
        "write /dev/fixture",
    );
}

#[test]
fn copy_paste_workspace_searches_and_filters() {
    type PrepareScreen = fn(&mut App);
    let cases: &[(Screen, PrepareScreen)] = &[
        (Screen::Tasks, |app| app.task_filter_editing = true),
        (Screen::Tasks, |app| {
            app.task_filter_editing = true;
            app.task_filter_field = TaskFilterField::Task;
        }),
        (Screen::Tasks, |app| {
            app.task_filter_editing = true;
            app.task_filter_field = TaskFilterField::Worker;
        }),
        (Screen::Logs, |app| app.logs.searching = true),
        (Screen::Logs, |app| app.internal_logs.searching = true),
        (Screen::Recipes, |app| app.metadata_searching = true),
        (Screen::Devtool, |app| app.metadata_searching = true),
        (Screen::Layers, |app| app.metadata_searching = true),
        (Screen::Configuration, |app| app.metadata_searching = true),
        (Screen::Images, |app| app.metadata_searching = true),
        (Screen::Images, |app| app.image_artifact_searching = true),
        (Screen::Dependencies, |app| {
            app.dependency_graph_searching = true
        }),
        (Screen::Packages, |app| app.package_searching = true),
        (Screen::Sdk, |app| app.sdk_artifact_searching = true),
        (Screen::Testing, |app| app.test_result_searching = true),
        (Screen::Security, |app| app.security.searching = true),
        (Screen::Qa, |app| app.qa.searching = true),
        (Screen::Compatibility, |app| {
            app.compatibility_ui.searching = true
        }),
        (Screen::TerminalSessions, |app| {
            app.terminal.mode = TerminalWorkbenchMode::Search
        }),
        (Screen::TerminalSessions, |app| {
            app.terminal.mode = TerminalWorkbenchMode::Rename
        }),
        (Screen::Settings, |app| {
            app.keymap_preferences_ui.open = true;
            app.keymap_preferences_ui.searching = true;
        }),
        (Screen::RawMode, |app| app.raw_mode.search.editing = true),
        (Screen::RawMode, |app| app.raw_mode.output.searching = true),
        (Screen::RawMode, |app| {
            app.raw_mode.favorite_rename = Some(String::new())
        }),
        (Screen::Dashboard, |app| {
            update(app, Action::OpenCommandPalette);
        }),
        (Screen::Dashboard, |app| {
            update(app, Action::OpenGlobalSearch);
        }),
    ];
    for (screen, prepare) in cases {
        let mut app = App::new(32, 4096);
        app.screen = *screen;
        app.focus = FocusTarget::Workspace;
        prepare(&mut app);
        verify_field(&app, &format!("{screen:?}"), "e q / 猫");
    }
}

#[test]
fn copy_paste_build_environment_and_hardware_inputs() {
    for field in [
        BuildEnvironmentField::Source,
        BuildEnvironmentField::Build,
        BuildEnvironmentField::Script,
    ] {
        let mut app = App::new(32, 4096);
        app.screen = Screen::BuildEnvironment;
        app.focus = FocusTarget::Workspace;
        app.build_environment_draft = Some(BuildEnvironmentDraft {
            source: String::new(),
            build: String::new(),
            script: String::new(),
            field,
            editing: true,
        });
        verify_field(&app, &format!("build path {field:?}"), "/tmp/build 猫");
    }
    let mut app = App::new(32, 4096);
    app.screen = Screen::Hardware;
    app.hardware.projects.visible = true;
    app.hardware.projects.form = Some(HardwareProjectForm::Name {
        value: String::new(),
    });
    verify_field(&app, "hardware project name", "Project 猫");

    for source in [
        TextAreaPasteSource::Clipboard,
        TextAreaPasteSource::BracketedPaste,
    ] {
        app.hardware.projects.form = Some(HardwareProjectForm::Progress {
            values: [10; 6],
            stage: 1,
            digits: "10".into(),
        });
        assert_eq!(focused_text_copy(&app).as_deref(), Some("10"));
        assert!(text_paste_actions(&app, "101".into(), source).is_err());
        let actions = text_paste_actions(&app, "35".into(), source)
            .unwrap()
            .unwrap();
        for action in actions {
            assert_eq!(update(&mut app, action), None);
        }
        assert_eq!(focused_text_copy(&app).as_deref(), Some("35"));
    }
}

#[test]
fn copy_paste_maintenance_fields_does_not_toggle_or_submit() {
    let run = |dialog, label, payload| {
        dialog_field(Dialog::Maintenance(Box::new(dialog)), label, payload)
    };
    for field in [
        MaintenanceReadinessField::Targets,
        MaintenanceReadinessField::Output,
        MaintenanceReadinessField::Log,
        MaintenanceReadinessField::Timeout,
    ] {
        run(
            MaintenanceDialog::ReadinessForm(Box::new(MaintenanceReadinessDraft {
                field,
                ..Default::default()
            })),
            "sstate readiness",
            if field == MaintenanceReadinessField::Timeout {
                "5"
            } else {
                "path with spaces"
            },
        );
    }
    run(
        MaintenanceDialog::CleanupForm(Box::new(MaintenanceCleanupDraft {
            field: MaintenanceCleanupField::Jobs,
            cache_dir: "/tmp/cache".into(),
            stamps_dirs: Vec::new(),
            duplicates: true,
            orphans: false,
            unreferenced_by_stamps: false,
            jobs: String::new(),
            validation: None,
        })),
        "sstate cleanup jobs",
        "12",
    );
    run(
        MaintenanceDialog::PrServiceForm(Box::new(MaintenancePrServiceDraft {
            operation: PrServiceOperation::Import,
            file: String::new(),
            build_dir: "/tmp/build".into(),
            endpoint: "localhost:0".into(),
            validation: None,
        })),
        "PR service file",
        "/tmp/PR data",
    );
    let mut app = App::new(32, 4096);
    app.dialogs.push_back(Dialog::Maintenance(Box::new(
        MaintenanceDialog::ReadinessForm(Box::new(MaintenanceReadinessDraft {
            field: MaintenanceReadinessField::Mode,
            ..Default::default()
        })),
    )));
    assert!(!text_paste_active(&app));
    assert_eq!(focused_text_copy(&app), None);
}

#[test]
fn copy_paste_all_kernel_debug_text_fields_excludes_option_selectors() {
    for tool in KernelDebugTool::ALL {
        if tool.program().is_none() && !tool.configuration_prep() {
            continue;
        }
        let mut draft = KernelDebugDraft::new(tool);
        draft.ssh = tool.runtime_target();
        for (selection, field) in draft.fields().into_iter().enumerate() {
            let dialog = Dialog::KernelDebug(KernelDebugDialog {
                draft: draft.clone(),
                selection,
                guide_scroll: 0,
                error: None,
            });
            if matches!(
                field,
                KernelDebugField::Destination
                    | KernelDebugField::QemuBootMode
                    | KernelDebugField::InstrumentationPreset
            ) {
                let mut app = App::new(32, 4096);
                app.dialogs.push_back(dialog);
                assert!(!text_paste_active(&app), "{tool:?}/{field:?}");
                assert_eq!(focused_text_copy(&app), None);
            } else {
                dialog_field(dialog, &format!("{tool:?}/{field:?}"), "23");
            }
        }
    }
}

#[test]
fn copy_paste_all_devtool_utility_text_fields_excludes_choices() {
    for command in DevtoolUtilityCommand::ALL {
        let mut utility = YoctoUtilityDialog::new(YoctoUtilityCommand::Devtool(command));
        for (selection, (label, _, kind)) in utility.fields().into_iter().enumerate() {
            utility.selected_field = selection;
            let dialog = Dialog::YoctoUtility(utility.clone());
            if kind == YoctoUtilityFieldKind::Text {
                dialog_field(dialog, &format!("{command:?}/{label}"), "example value");
            } else {
                let mut app = App::new(32, 4096);
                app.dialogs.push_back(dialog);
                assert!(!text_paste_active(&app));
                assert_eq!(focused_text_copy(&app), None);
            }
        }
    }
}
