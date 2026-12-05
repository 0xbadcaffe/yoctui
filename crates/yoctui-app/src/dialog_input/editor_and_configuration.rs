pub fn recipe_editor_action(editor: &yoctui_model::RecipeEditor, key: Input) -> Option<Action> {
    use yoctui_model::{RecipeEditorFocus as Focus, TextAreaMode};

    if editor.large_preview() && matches!(key, Input::CtrlB | Input::CtrlS | Input::Alt('g') | Input::Char('G')) {
        return None;
    }

    if editor.context != yoctui_model::SourceEditorContext::Recipe && key == Input::CtrlB {
        return None;
    }
    if editor.context != yoctui_model::SourceEditorContext::Recipe
        && !editor.searching && editor.document.mode() != TextAreaMode::Insert
        && key == Input::Char('/') {
        return Some(Action::BeginRecipeEditorSearch);
    }
    match key {
        Input::Alt('f') | Input::CtrlShiftF => {
            return Some(Action::OpenRecipeEditorWorkspaceSearch);
        }
        Input::Alt('g') => return Some(Action::OpenRecipeEditorGitUi),
        _ => {}
    }

    if editor.searching {
        return match key {
            Input::Char(character) => Some(Action::AppendRecipeEditorSearch(character)),
            Input::Backspace => Some(Action::BackspaceRecipeEditorSearch),
            Input::Enter | Input::Esc => Some(Action::FinishRecipeEditorSearch),
            _ => None,
        };
    }

    if editor.context == yoctui_model::SourceEditorContext::DeviceTree
        && editor.focus == Focus::Document
        && editor.document.mode() != TextAreaMode::Insert
    {
        let line = match key {
            Input::Home => Some(0),
            Input::End => Some(usize::MAX),
            _ => None,
        };
        if let Some(line) = line {
            return Some(Action::EditRecipeEditor(yoctui_model::PopupEditorCommand::SelectPosition {
                line,
                column: 0,
                extend: false,
            }));
        }
    }

    if editor.focus == Focus::Files {
        return match key {
            Input::Esc | Input::Char('q') => Some(Action::CloseRecipeEditor),
            Input::Up | Input::Char('k') => Some(Action::SelectRecipeEditorFile { delta: -1 }),
            Input::Down | Input::Char('j') => Some(Action::SelectRecipeEditorFile { delta: 1 }),
            Input::PageUp => Some(Action::SelectRecipeEditorFile { delta: -10 }),
            Input::PageDown => Some(Action::SelectRecipeEditorFile { delta: 10 }),
            Input::Home => Some(Action::SelectRecipeEditorFile { delta: isize::MIN }),
            Input::End => Some(Action::SelectRecipeEditorFile { delta: isize::MAX }),
            Input::Enter | Input::Tab => Some(Action::FocusRecipeEditor(Focus::Document)),
            Input::Char('e') => Some(Action::OpenRecipeEditorExternal),
            Input::Alt('g') | Input::Char('G') => Some(Action::OpenRecipeEditorGitUi),
            Input::CtrlS => Some(Action::SaveRecipeEditor),
            Input::CtrlB => Some(Action::BeginRecipeEditorBuild),
            Input::CtrlF => Some(Action::BeginRecipeEditorSearch),
            Input::CtrlShiftF => Some(Action::OpenRecipeEditorWorkspaceSearch),
            Input::Char('/') => Some(Action::OpenGlobalSearch),
            _ => None,
        };
    }

    match key {
        Input::CtrlS => Some(Action::SaveRecipeEditor),
        Input::CtrlB => Some(Action::BeginRecipeEditorBuild),
        Input::CtrlF => Some(Action::BeginRecipeEditorSearch),
        Input::CtrlShiftF => Some(Action::OpenRecipeEditorWorkspaceSearch),
        Input::Esc | Input::Char('q') if editor.large_preview() => Some(Action::CloseRecipeEditor),
        Input::Tab | Input::BackTab if editor.large_preview() => None,
        Input::Char('e') if editor.document.mode() != TextAreaMode::Insert && !editor.large_preview() => {
            Some(Action::OpenRecipeEditorExternal)
        }
        Input::Char('G') if editor.document.mode() != TextAreaMode::Insert => {
            Some(Action::OpenRecipeEditorGitUi)
        }
        Input::Tab | Input::BackTab => Some(Action::FocusRecipeEditor(Focus::Files)),
        Input::Char('/') if editor.document.mode() != TextAreaMode::Insert => {
            Some(Action::OpenGlobalSearch)
        }
        Input::Char('n') if editor.document.mode() != TextAreaMode::Insert => {
            Some(Action::NextRecipeEditorMatch { backwards: false })
        }
        Input::Alt('n') | Input::Char('N') if editor.document.mode() != TextAreaMode::Insert => {
            Some(Action::NextRecipeEditorMatch { backwards: true })
        }
        Input::Esc if editor.document.mode() == TextAreaMode::Normal => {
            Some(Action::FocusRecipeEditor(Focus::Files))
        }
        input => {
            popup_editor_action(editor.document.editing, input).and_then(|action| match action {
                Action::EditActivePopup(command) => Some(Action::EditRecipeEditor(command)),
                _ => None,
            })
        }
    }
}

pub fn config_workspace_action(searching: bool, key: Input) -> Option<Action> {
    if searching {
        return match key {
            Input::Char(character) => Some(Action::AppendMetadataQuery(character)),
            Input::Backspace => Some(Action::BackspaceMetadataQuery),
            Input::CtrlU => Some(Action::ClearMetadataQuery),
            Input::Enter | Input::Esc => Some(Action::FinishMetadataSearch),
            _ => None,
        };
    }
    if let Some(delta) = collection_scroll_delta(key) {
        return Some(Action::SelectConfigVariable { delta });
    }
    match key {
        Input::Up | Input::Char('k') => Some(Action::SelectConfigVariable { delta: -1 }),
        Input::Down | Input::Char('j') => Some(Action::SelectConfigVariable { delta: 1 }),
        Input::Enter => Some(Action::BeginSelectedConfigDetail),
        Input::Alt('c') | Input::Char('C') => Some(Action::CopySelectedConfigEffective),
        Input::Alt('u') | Input::Char('U') => Some(Action::CopySelectedConfigUnexpanded),
        Input::Char('s') => Some(Action::OpenConfigScopePicker),
        Input::Char('c') => Some(Action::OpenConfigComparison),
        Input::Alt('e') | Input::Char('E') => Some(Action::BeginConfigEdit),
        Input::Char('/') => Some(Action::BeginMetadataSearch),
        Input::CtrlU => Some(Action::ClearMetadataQuery),
        Input::Char('o') => Some(Action::OpenSelectedConfigSource),
        _ => None,
    }
}

pub fn config_source_picker_action(key: Input) -> Option<Action> {
    match key {
        Input::Enter => Some(Action::OpenSelectedConfigSourceChoice),
        Input::Esc | Input::Left => Some(Action::CancelConfigSourcePicker),
        _ => row_or_page_delta(key).map(|delta| Action::SelectConfigSource { delta }),
    }
}

pub fn config_scope_picker_action(key: Input) -> Option<Action> {
    match key {
        Input::Enter => Some(Action::ConfirmConfigScope),
        Input::Esc | Input::Left => Some(Action::CancelConfigScopePicker),
        _ => row_or_page_delta(key).map(|delta| Action::SelectConfigScope { delta }),
    }
}

pub fn config_compare_dialog_action(key: Input) -> Option<Action> {
    matches!(key, Input::Enter | Input::Esc).then_some(Action::CloseConfigComparison)
}

pub fn config_edit_dialog_action(key: Input) -> Option<Action> {
    match key {
        Input::Char(character) => Some(Action::AppendConfigEdit(character)),
        Input::Backspace => Some(Action::BackspaceConfigEdit),
        Input::Enter => Some(Action::PreviewConfigEdit),
        Input::Esc => Some(Action::CancelConfigEdit),
        _ => None,
    }
}

pub fn config_edit_confirmation_action(key: Input) -> Option<Action> {
    match key {
        Input::Enter => Some(Action::ConfirmConfigEdit),
        Input::Esc => Some(Action::CancelConfigEditConfirmation),
        _ => None,
    }
}
