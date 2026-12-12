//! Focused typed paste mapping. Payload characters can never become shortcuts.
use yoctui_model::{
    Action, App, Dialog, FocusTarget, KernelDebugAction, KernelDebugField, PopupEditorCommand,
    RecipeEditorFocus, Screen, TerminalWorkbenchMode, TextAreaPasteSource, TextAreaState,
};

mod plain_fields;

enum Target<'a> {
    Workbench,
    Popup,
    FieldPopup,
    Recipe,
    Value(&'a str, fn(String) -> Action),
    LineEditor(&'a TextAreaState, fn(String) -> Action),
    Utility(String),
    Maintenance(&'a yoctui_model::MaintenanceDialog, String),
    HardwareProgress(u8),
    Raw(&'a TextAreaState, Option<yoctui_model::RawParameterId>),
    RawRecipeSearch(&'a str),
    Single(&'a str, fn(char) -> Action),
}

pub fn popup_accepts_text_paste(app: &App) -> bool {
    match app.active_dialog() {
        Some(
            Dialog::BuildEnvironmentEditor(editor)
            | Dialog::BuildEnvironmentCloneEditor(editor)
            | Dialog::BbmaskEdit(editor)
            | Dialog::SdkPublishTomlEditor(editor)
            | Dialog::SdkNativeTomlEditor(editor),
        ) => editor.editing,
        Some(
            Dialog::ConfigEdit { editor, .. }
            | Dialog::BuildTarget { editor, .. }
            | Dialog::WicCreateTomlEditor { editor, .. }
            | Dialog::TestLaunchTomlEditor { editor, .. }
            | Dialog::TestResultImportTomlEditor { editor, .. }
            | Dialog::TestComparisonTomlEditor { editor, .. }
            | Dialog::TestJunitTomlEditor { editor, .. },
        ) => editor.editing,
        Some(Dialog::Security(yoctui_model::SecurityDialog::Import { editor, .. }))
        | Some(Dialog::Qa(yoctui_model::QaDialog::Import { editor, .. })) => editor.editing,
        Some(Dialog::SstateCache(dialog)) => {
            matches!(dialog.as_ref(), yoctui_model::SstateCacheDialog::Configure { editor, .. } if editor.editing)
        }
        Some(Dialog::Maintenance(dialog)) => match dialog.as_ref() {
            yoctui_model::MaintenanceDialog::ReadinessToml { editor, .. }
            | yoctui_model::MaintenanceDialog::CleanupToml { editor, .. }
            | yoctui_model::MaintenanceDialog::PrServiceToml { editor, .. }
            | yoctui_model::MaintenanceDialog::LockedCacheToml { editor, .. }
            | yoctui_model::MaintenanceDialog::BuildHistoryToml { editor, .. }
            | yoctui_model::MaintenanceDialog::GitArchiveToml { editor, .. } => editor.editing,
            _ => false,
        },
        _ => false,
    }
}

fn target(app: &App) -> Option<Target<'_>> {
    if app.menu.is_open()
        || app.onboarding.open
        || app.saved_builds.environment.loading
        || app.terminal.mode == TerminalWorkbenchMode::KillConfirmation
    {
        return None;
    }
    // Workspace search overlays a retained editor. The visible search must own
    // paste, not the document or dialog underneath it.
    if app.command_palette_open {
        return Some(Target::Single(
            &app.command_palette_query,
            Action::AppendCommandPaletteQuery,
        ));
    }
    if app.keymap_preferences_ui.open {
        let ui = &app.keymap_preferences_ui;
        return (ui.searching && ui.capture.is_none()).then_some(Target::Single(
            &ui.query,
            Action::AppendKeymapPreferenceQuery,
        ));
    }
    if popup_accepts_text_paste(app) {
        return Some(
            if matches!(
                app.active_dialog(),
                Some(
                    Dialog::ConfigEdit { .. } | Dialog::BuildTarget { .. } | Dialog::BbmaskEdit(_)
                )
            ) {
                Target::FieldPopup
            } else {
                Target::Popup
            },
        );
    }
    use yoctui_model::{HardwareProjectAction as H, WorkbenchAction as W};
    match app.active_dialog() {
        Some(Dialog::BitBakeSetup(wizard)) if wizard.preparing.is_none() => {
            return Some(Target::LineEditor(wizard.editor.as_ref()?, |text| {
                Action::BitBakeSetup(yoctui_model::BitBakeSetupAction::Insert(text))
            }));
        }
        Some(Dialog::BitBakeSetupOperation(dialog)) if dialog.preparing.is_none() => {
            return Some(Target::LineEditor(dialog.editor.as_ref()?, |text| {
                Action::BitBakeSetup(yoctui_model::BitBakeSetupAction::Manage(
                    yoctui_model::SetupManageAction::Insert(text),
                ))
            }));
        }
        Some(Dialog::DtcDecompile(dialog)) if dialog.browser.is_none() => {
            return Some(Target::LineEditor(dialog.editor.as_ref()?, |text| {
                Action::DtcDecompile(yoctui_model::DtcDecompileAction::Insert(text))
            }));
        }
        Some(Dialog::KernelDebug(dialog))
            if app.kernel_debug.fields_editable()
                && (dialog.draft.tool.program().is_some()
                    || dialog.draft.tool.configuration_prep()) =>
        {
            let field = dialog.draft.fields().get(dialog.selection).copied()?;
            return (!matches!(
                field,
                KernelDebugField::Destination
                    | KernelDebugField::QemuBootMode
                    | KernelDebugField::InstrumentationPreset
            ))
            .then_some(Target::Value(dialog.draft.value(field), |text| {
                Action::KernelDebug(KernelDebugAction::Insert(text))
            }));
        }
        Some(Dialog::RecipeEditor(editor)) if editor.searching => {
            return Some(Target::Single(
                &editor.document.search_state().query,
                Action::AppendRecipeEditorSearch,
            ));
        }
        Some(Dialog::RecipeEditor(editor))
            if editor.focus == RecipeEditorFocus::Document && editor.document.editing =>
        {
            return Some(Target::Recipe);
        }
        Some(Dialog::EnvironmentSetup(setup)) => {
            return Some(Target::LineEditor(setup.editor.as_ref()?, |text| {
                Action::EnvironmentSetup(yoctui_model::EnvironmentSetupAction::Insert(text))
            }));
        }
        Some(Dialog::Maintenance(dialog)) => {
            return crate::maintenance_input::maintenance_text_value(dialog)
                .map(|value| Target::Maintenance(dialog, value));
        }
        Some(dialog) => return plain_fields::dialog_field(dialog),
        None => {}
    }
    if crate::workbench_owns_input(app) {
        if let Some(d) = &app.workbench.debug_dialog {
            if d.loading || d.field == 0 {
                return None;
            }
            return Some(Target::Single(d.config.fields().get(d.field)?, |c| {
                Action::Workbench(W::DebugText(c))
            }));
        }
        if app.workbench.tab_picker.is_some() {
            return None;
        }
        if let Some(form) = &app.workbench.form {
            return app
                .workbench
                .folder_browser
                .as_ref()
                .is_none_or(|browser| browser.editing_path)
                .then_some(Target::Single(&form.text, |c| {
                    Action::Workbench(W::FormText(c))
                }));
        }
        if app.workbench.menu.is_some() {
            return None;
        }
        return match app.workbench.current()?.focus {
            yoctui_model::WorkbenchFocus::Editor => Some(Target::Workbench),
            yoctui_model::WorkbenchFocus::Terminal => plain_fields::terminal_field(app),
            _ => None,
        };
    }
    if app.screen == Screen::Hardware
        && app.hardware.projects.visible
        && !app.hardware.projects.loading
        && app.hardware.removal_pending.is_none()
        && let Some(form) = &app.hardware.projects.form
    {
        use yoctui_model::{HardwareAction, HardwareProjectForm};
        return match form {
            HardwareProjectForm::Name { value } => Some(Target::Single(value, |c| {
                Action::Hardware(HardwareAction::Project(H::EditName(c)))
            })),
            HardwareProjectForm::Progress { values, stage, .. } => {
                values.get(*stage).copied().map(Target::HardwareProgress)
            }
        };
    }

    if app.screen == Screen::RawMode
        && matches!(app.focus, FocusTarget::Workspace | FocusTarget::Dialog)
        && let Some(
            action @ (yoctui_model::RawModeAction::EditParameterInput { .. }
            | yoctui_model::RawModeAction::EditAdditionalArguments(_)),
        ) = crate::raw_mode_input(app, crate::Input::CtrlV)
    {
        let form = app.raw_mode.form.as_ref()?;
        return Some(match action {
            yoctui_model::RawModeAction::EditParameterInput { parameter, .. } => {
                Target::Raw(&form.fields.get(&parameter)?.editor, Some(parameter))
            }
            _ => Target::Raw(&form.additional_arguments.editor, None),
        });
    }
    if app.screen == Screen::RawMode
        && matches!(app.focus, FocusTarget::Workspace | FocusTarget::Dialog)
    {
        use yoctui_model::RawModeAction as Raw;
        if app.raw_mode.favorite_confirmation.is_some() {
            return None;
        }
        if let Some(name) = &app.raw_mode.favorite_rename {
            return Some(Target::Single(name, |c| {
                Action::RawMode(Raw::AppendFavoriteName(c))
            }));
        }
        if let Some(picker) = &app.raw_mode.recipe_picker {
            return Some(Target::RawRecipeSearch(&picker.query));
        }
        if app.raw_mode.search.editing {
            return Some(Target::Single(&app.raw_mode.search.query, |c| {
                Action::RawMode(Raw::AppendSearch(c))
            }));
        }
        if app.raw_mode.output.searching {
            return Some(Target::Single(&app.raw_mode.output.query, |c| {
                Action::RawMode(Raw::AppendOutputSearch(c))
            }));
        }
    }
    if app.focus != FocusTarget::Workspace {
        return None;
    }
    if app.screen == Screen::Hardware
        && app.hardware.removal_pending.is_none()
        && let Some(viewer) = app
            .hardware
            .viewer
            .as_ref()
            .filter(|viewer| viewer.searching)
    {
        return Some(Target::Single(&viewer.query, |c| {
            Action::Hardware(yoctui_model::HardwareAction::AppendSearch(c))
        }));
    }
    plain_fields::workspace_field(app)
}

/// Copy the whole value in plain fields, or the selection in a line editor.
pub fn focused_text_copy(app: &App) -> Option<String> {
    match target(app) {
        Some(
            Target::Single(value, _) | Target::Value(value, _) | Target::RawRecipeSearch(value),
        ) => Some(value.to_owned()),
        Some(Target::Utility(value) | Target::Maintenance(_, value)) => Some(value),
        Some(Target::HardwareProgress(value)) => Some(value.to_string()),
        Some(Target::LineEditor(editor, _) | Target::Raw(editor, _)) => {
            Some(editor.selected_text().unwrap_or(&editor.text).to_owned())
        }
        None if app.screen == Screen::Hardware
            && app.focus == FocusTarget::Workspace
            && app.active_dialog().is_none()
            && !app.menu.is_open()
            && !app.command_palette_open =>
        {
            let viewer = app.hardware.viewer.as_ref()?;
            (!viewer.loading && viewer.error.is_none() && !viewer.searchable_text.is_empty())
                .then(|| viewer.searchable_text.join("\n"))
        }
        // Document editors keep their existing selection/line copy and yank behavior.
        _ => None,
    }
}

pub fn text_paste_active(app: &App) -> bool {
    target(app).is_some()
}

pub fn text_paste_actions(
    app: &App,
    text: String,
    source: TextAreaPasteSource,
) -> Result<Option<Vec<Action>>, String> {
    let Some(target) = target(app) else {
        return Ok(None);
    };
    if text.len() > yoctui_model::TEXTAREA_MAX_PASTE_BYTES {
        return Err("Paste exceeds the 256 KiB limit.".into());
    }
    let actions = match target {
        Target::Workbench => vec![Action::Workbench(yoctui_model::WorkbenchAction::Edit(
            PopupEditorCommand::PasteText { text, source },
        ))],
        Target::Popup => vec![Action::EditActivePopup(PopupEditorCommand::PasteText {
            text,
            source,
        })],
        Target::Recipe => vec![Action::EditRecipeEditor(PopupEditorCommand::PasteText {
            text,
            source,
        })],
        Target::Raw(_, parameter) => {
            let text = text.trim_end_matches(['\r', '\n']).to_owned();
            if text.is_empty() {
                return Ok(Some(Vec::new()));
            }
            let command = PopupEditorCommand::PasteText { text, source };
            vec![Action::RawMode(match parameter {
                Some(parameter) => {
                    yoctui_model::RawModeAction::EditParameterInput { parameter, command }
                }
                None => yoctui_model::RawModeAction::EditAdditionalArguments(command),
            })]
        }
        Target::RawRecipeSearch(_) => vec![Action::RawMode(
            yoctui_model::RawModeAction::PasteRecipePickerQuery(text.trim().to_owned()),
        )],
        target => {
            if text.chars().any(char::is_control)
                || text.len() > yoctui_model::MAX_KERNEL_DEBUG_FIELD_BYTES
            {
                return Err("Single-line paste must be at most 4096 bytes and contain no control characters/newlines.".into());
            }
            match target {
                Target::Value(_, action) | Target::LineEditor(_, action) => vec![action(text)],
                Target::Maintenance(dialog, _) => {
                    crate::maintenance_input::maintenance_text_paste(dialog, &text)?
                        .into_iter()
                        .collect()
                }
                Target::HardwareProgress(_) => {
                    use yoctui_model::{HardwareAction, HardwareProjectAction};
                    let project = |action| Action::Hardware(HardwareAction::Project(action));
                    if text.len() > 3
                        || !text.bytes().all(|byte| byte.is_ascii_digit())
                        || !text.parse::<u8>().is_ok_and(|value| value <= 100)
                    {
                        return Err("Progress must be a whole number between 0 and 100.".into());
                    }
                    std::iter::once(project(HardwareProjectAction::SelectStage { delta: 0 }))
                        .chain(
                            text.chars()
                                .map(|c| project(HardwareProjectAction::ProgressDigit(c))),
                        )
                        .collect()
                }
                Target::Utility(_) => text.chars().map(Action::AppendYoctoUtilityField).collect(),
                Target::FieldPopup => {
                    vec![Action::EditActivePopup(PopupEditorCommand::PasteText {
                        text,
                        source,
                    })]
                }
                Target::Single(_, action) => text.chars().map(action).collect(),
                _ => unreachable!(),
            }
        }
    };
    Ok(Some(actions))
}
