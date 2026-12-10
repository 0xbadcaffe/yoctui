use super::*;

const READ_SOURCE: &str = "Read source file";
const SAVE_SOURCE: &str = "Save source file";

impl InteractiveRuntime {
    pub(in crate::interactive_runtime) fn source_editor_loading(&self) -> bool {
        self.command_io
            .active
            .iter()
            .any(|job| job.label == READ_SOURCE)
    }

    pub(in crate::interactive_runtime) fn load_source_file(
        &mut self,
        path: PathBuf,
        external: bool,
    ) {
        let Some(Dialog::RecipeEditor(editor)) = self.app.active_dialog() else {
            return;
        };
        // A new editor can be opened after leaving the old one while its read
        // is running. Only the latest request may write into the editor.
        self.command_io.active.retain(|job| {
            if job.label == READ_SOURCE {
                job.task.abort();
                return false;
            }
            true
        });
        let context = editor.context;
        let root = editor.root.clone();
        let apply_path = path.clone();
        self.start_command_io(READ_SOURCE, false, async move {
            let result = tokio::task::spawn_blocking(move || {
                crate::recipe_editor::read_editor_text(context, &root, &path)
            })
            .await
            .map_err(|error| error.to_string())
            .and_then(|result| result.map_err(|error| error.to_string()));
            let outcome = outcome(&result);
            let apply: Apply = Box::new(move |runtime| {
                if let Some(Dialog::RecipeEditor(editor)) = runtime.app.active_dialog()
                    && editor.context == context
                    && editor.selected_path().as_ref() == Some(&apply_path)
                    && let Ok(content) = result
                {
                    let action = if external {
                        Action::LoadRecipeEditorExternalContent(content)
                    } else {
                        Action::LoadRecipeEditorContent(content)
                    };
                    let _ = update(&mut runtime.app, action);
                }
            });
            (outcome, Some(apply))
        });
    }

    pub(in crate::interactive_runtime) fn save_source_file(
        &mut self,
        root: PathBuf,
        path: PathBuf,
        content: String,
        expected: TextAreaRevision,
    ) {
        let Some(Dialog::RecipeEditor(editor)) = self.app.active_dialog() else {
            return;
        };
        let context = editor.context;
        self.start_command_io(SAVE_SOURCE, false, async move {
            let result = tokio::task::spawn_blocking(move || {
                crate::recipe_editor::write_editor_text(context, &root, &path, &content, expected)?;
                Ok::<_, anyhow::Error>((path, content))
            })
            .await
            .map_err(|error| error.to_string())
            .and_then(|result| result.map_err(|error| error.to_string()));
            let outcome = outcome(&result);
            let apply: Apply = Box::new(move |runtime| {
                if let Ok((path, content)) = result
                    && let Some(Dialog::RecipeEditor(editor)) = runtime.app.active_dialog_mut()
                    && editor.context == context
                    && editor.selected_path().as_ref() == Some(&path)
                    && editor.document.base_revision() == expected
                {
                    if editor.document.text == content {
                        let _ = update(&mut runtime.app, Action::RecipeEditorSaved);
                    } else {
                        editor.document.record_saved_text(content);
                        editor.refresh_language_and_validation();
                    }
                }
            });
            (outcome, Some(apply))
        });
    }

    pub(in crate::interactive_runtime) fn open_recipe_workspace(
        &mut self,
        recipe: String,
        root: PathBuf,
    ) {
        if self.app.workbench.recovering {
            self.app.workbench.deferred_recipe = Some((recipe, root));
            self.app.screen = Screen::Workbench;
            self.app.focus = yoctui_model::FocusTarget::Workspace;
            return;
        }
        self.start_command_io("Open recipe workspace", true, async move {
            let result = prepare_recipe_workspace(recipe, root).await;
            let outcome = outcome(&result);
            let apply = result.ok().map(apply_action);
            (outcome, apply)
        });
    }
}
