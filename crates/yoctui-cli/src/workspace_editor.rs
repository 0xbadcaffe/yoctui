//! Workspace editor.
use super::*;

#[cfg(test)]
pub(crate) fn recipe_editor_files(root: &Path) -> Result<Vec<PathBuf>> {
    fn visit(root: &Path, directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        if files.len() > yoctui_model::MAX_RECIPE_EDITOR_FILES {
            return Ok(());
        }
        for entry in fs::read_dir(directory)? {
            if files.len() > yoctui_model::MAX_RECIPE_EDITOR_FILES {
                break;
            }
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                if entry.file_name() != ".git" {
                    visit(root, &path, files)?;
                }
            } else if file_type.is_file()
                && entry.metadata()?.len() <= 1_048_576
                && let Ok(relative) = path.strip_prefix(root)
            {
                files.push(relative.to_path_buf());
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    visit(root, root, &mut files)?;
    files.sort();
    Ok(files)
}

pub(crate) async fn prepare_recipe_workspace(recipe: String, root: PathBuf) -> Result<Action> {
    // Workbench expands directories lazily. Validate only the root.
    let root = tokio::fs::canonicalize(&root)
        .await
        .with_context(|| format!("Could not open recipe workspace {}", root.display()))?;
    Ok(Action::Workbench(
        yoctui_model::WorkbenchAction::OpenRecipe { recipe, root },
    ))
}

pub(crate) fn prepare_single_workspace_file(
    app: &mut App,
    label: String,
    path: PathBuf,
) -> Option<PathBuf> {
    let Some(root) = path.parent().map(Path::to_path_buf) else {
        app.notification = Some("The generated DTS has no parent directory.".into());
        return None;
    };
    let Some(file) = path.file_name().map(PathBuf::from) else {
        app.notification = Some("The generated DTS has no filename.".into());
        return None;
    };
    if let Some(Effect::LoadRecipeEditorFile(path)) = compatibility_workspace_action(
        app,
        Action::OpenRecipeEditor {
            recipe: label,
            root,
            files: vec![file],
        },
    ) {
        if let Some(Dialog::RecipeEditor(editor)) = app.active_dialog_mut() {
            editor.context = yoctui_model::SourceEditorContext::DeviceTree;
            editor.focus = yoctui_model::RecipeEditorFocus::Document;
        }
        return Some(path);
    }
    None
}

#[cfg(test)]
#[path = "tests/workspace_editor.rs"]
mod tests;
