use super::*;
use yoctui_model::*;

fn editor() -> TextAreaState {
    let mut editor = TextAreaState::new("before payload after".into());
    editor.set_mode(TextAreaMode::Insert);
    editor.select_range(7, 14);
    editor
}

#[test]
fn copy_paste_every_shared_popup_editor_uses_selection_and_undo() {
    let result = TestResultIdentity {
        path: "/tmp/results.json".into(),
        byte_size: 1,
        modified_at: std::time::UNIX_EPOCH,
        fingerprint: String::new(),
    };
    let multiline = [
        Dialog::BuildEnvironmentEditor(editor()),
        Dialog::BuildEnvironmentCloneEditor(editor()),
        Dialog::WicCreateTomlEditor {
            editor: editor(),
            validation_error: None,
        },
        Dialog::SdkPublishTomlEditor(editor()),
        Dialog::SdkNativeTomlEditor(editor()),
        Dialog::TestLaunchTomlEditor {
            editor: editor(),
            family: TestFamily::OeSelftest,
            validation_error: None,
        },
        Dialog::TestResultImportTomlEditor {
            editor: editor(),
            validation_error: None,
        },
        Dialog::TestComparisonTomlEditor {
            editor: editor(),
            validation_error: None,
        },
        Dialog::TestJunitTomlEditor {
            result,
            editor: editor(),
            validation_error: None,
        },
        Dialog::Security(SecurityDialog::Import {
            editor: editor(),
            validation_error: None,
        }),
        Dialog::Qa(QaDialog::Import {
            editor: editor(),
            validation_error: None,
        }),
        Dialog::SstateCache(Box::new(SstateCacheDialog::Configure {
            editor: editor(),
            build_directory: "/build".into(),
            validation: None,
        })),
    ];
    let fields = [
        Dialog::BuildTarget {
            editor: editor(),
            task: None,
        },
        Dialog::ConfigEdit {
            editor: editor(),
            identity: VariableIdentity {
                name: "EXAMPLE".into(),
                recipe: None,
            },
        },
        Dialog::BbmaskEdit(editor()),
    ];
    let maintenance = [
        MaintenanceDialog::ReadinessToml {
            editor: editor(),
            validation_error: None,
        },
        MaintenanceDialog::CleanupToml {
            editor: editor(),
            validation_error: None,
        },
        MaintenanceDialog::PrServiceToml {
            editor: editor(),
            operation: PrServiceOperation::Import,
            validation_error: None,
        },
        MaintenanceDialog::LockedCacheToml {
            editor: editor(),
            validation_error: None,
        },
        MaintenanceDialog::BuildHistoryToml {
            editor: editor(),
            validation_error: None,
        },
        MaintenanceDialog::GitArchiveToml {
            editor: editor(),
            validation_error: None,
        },
    ];
    for (dialog, payload) in multiline
        .into_iter()
        .chain(
            maintenance
                .into_iter()
                .map(|dialog| Dialog::Maintenance(Box::new(dialog))),
        )
        .map(|dialog| (dialog, "猫\nexample"))
        .chain(fields.into_iter().map(|dialog| (dialog, "猫 path")))
    {
        for source in [
            TextAreaPasteSource::Clipboard,
            TextAreaPasteSource::BracketedPaste,
        ] {
            let mut app = App::new(32, 4096);
            app.dialogs.push_back(dialog.clone());
            let copy = Action::EditActivePopup(PopupEditorCommand::Copy);
            assert_eq!(
                update(&mut app, copy),
                Some(Effect::CopyToClipboard("payload".into()))
            );
            let actions = text_paste_actions(&app, payload.into(), source)
                .unwrap()
                .unwrap();
            assert_eq!(actions.len(), 1);
            for action in actions {
                assert_eq!(update(&mut app, action), None);
            }
            let pasted = format!("before {payload} after");
            for (line, column, extend) in [(0, 0, false), (usize::MAX, usize::MAX, true)] {
                let _ = update(
                    &mut app,
                    Action::EditActivePopup(PopupEditorCommand::SelectPosition {
                        line,
                        column,
                        extend,
                    }),
                );
            }
            assert_eq!(
                update(&mut app, Action::EditActivePopup(PopupEditorCommand::Copy)),
                Some(Effect::CopyToClipboard(pasted)),
                "{dialog:?}"
            );
            let _ = update(&mut app, Action::EditActivePopup(PopupEditorCommand::Undo));
            assert_eq!(
                update(&mut app, Action::EditActivePopup(PopupEditorCommand::Copy)),
                Some(Effect::CopyToClipboard("payload".into())),
                "{dialog:?}"
            );
        }
    }
}

#[test]
fn copy_paste_environment_wizard_path_and_fragment_editors_replace_selection() {
    let setup = Dialog::EnvironmentSetup(Box::new(EnvironmentSetup {
        values: std::array::from_fn(|_| String::new()),
        field: 0,
        script_detected: false,
        editor: Some(editor()),
        browser: None,
        error: None,
    }));
    let wizard = Dialog::BitBakeSetup(Box::new(BitBakeSetupWizard {
        values: std::array::from_fn(|_| String::new()),
        field: 2,
        editor: Some(editor()),
        root_only: false,
        review: false,
        preparing: None,
        error: None,
    }));
    let fragment = Dialog::BitBakeSetupOperation(Box::new(SetupOperationDialog {
        operation: SetupOperation::Enable,
        profile: BuildEnvironmentProfile {
            source_dir: "/src".into(),
            build_dir: "/build".into(),
            init_script: "/src/init".into(),
        },
        tool: "bitbake-setup".into(),
        fragment: String::new(),
        editor: Some(editor()),
        config_policy: 0,
        backup_conflicts: true,
        offline: false,
        preparing: None,
        error: None,
    }));
    for dialog in [setup, wizard, fragment] {
        for source in [
            TextAreaPasteSource::Clipboard,
            TextAreaPasteSource::BracketedPaste,
        ] {
            let mut app = App::new(32, 4096);
            app.dialogs.push_back(dialog.clone());
            assert_eq!(focused_text_copy(&app).as_deref(), Some("payload"));
            let actions = text_paste_actions(&app, "/tmp/path 猫".into(), source)
                .unwrap()
                .unwrap();
            for action in actions {
                assert_eq!(update(&mut app, action), None);
            }
            assert_eq!(
                focused_text_copy(&app).as_deref(),
                Some("before /tmp/path 猫 after"),
                "{dialog:?}"
            );
        }
    }
}

#[test]
fn workbench_form_and_debug_routes_are_separate_from_the_terminal() {
    let mut app = App::new(32, 4096);
    app.screen = Screen::Workbench;
    app.focus = FocusTarget::Workspace;
    for kind in [
        WorkbenchFormKind::Create,
        WorkbenchFormKind::Rename,
        WorkbenchFormKind::AddFolder,
        WorkbenchFormKind::NewFile,
        WorkbenchFormKind::Recipe,
        WorkbenchFormKind::Find,
    ] {
        app.workbench.form = Some(WorkbenchForm {
            kind,
            text: String::new(),
        });
        let actions = text_paste_actions(&app, "猫 file".into(), TextAreaPasteSource::Clipboard)
            .unwrap()
            .unwrap();
        for action in actions {
            assert_eq!(update(&mut app, action), None);
        }
        assert_eq!(
            focused_text_copy(&app).as_deref(),
            Some("猫 file"),
            "{kind:?}"
        );
    }
    app.workbench.folder_browser = Some(WorkbenchFolderBrowser {
        directory: "/tmp".into(),
        entries: Vec::new(),
        selection: 0,
        generation: 0,
        loading: false,
        error: None,
        editing_path: false,
    });
    assert!(!text_paste_active(&app));
    app.workbench.folder_browser.as_mut().unwrap().editing_path = true;
    assert!(text_paste_active(&app));
    app.workbench.form = None;
    for field in 1..WORKBENCH_DEBUG_FIELDS.len() {
        app.workbench.debug_dialog = Some(WorkbenchDebugDialog {
            config: WorkbenchDebugConfig::default(),
            field,
            loading: false,
            error: None,
        });
        let before = focused_text_copy(&app).unwrap();
        let actions = text_paste_actions(&app, "value".into(), TextAreaPasteSource::BracketedPaste)
            .unwrap()
            .unwrap();
        for action in actions {
            assert_eq!(update(&mut app, action), None);
        }
        assert_eq!(focused_text_copy(&app).unwrap(), format!("{before}value"));
    }
}
