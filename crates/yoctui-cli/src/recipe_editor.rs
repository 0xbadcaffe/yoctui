//! Recipe editor.
use super::*;
mod gitui;
pub(crate) use gitui::EditorGitUiIo;

#[cfg(test)]
pub(crate) fn read_source_editor_file(
    editor: &yoctui_model::RecipeEditor,
    path: &Path,
) -> Result<String> {
    read_editor_text(editor.context, &editor.root, path)
}

pub(crate) fn read_editor_text(
    context: yoctui_model::SourceEditorContext,
    root: &Path,
    path: &Path,
) -> Result<String> {
    if context != yoctui_model::SourceEditorContext::Recipe {
        hardware_io::text::validate_editor_path(context, root, path)?;
        return hardware_io::text::source_editor_content(path);
    }
    let metadata = fs::metadata(path)?;
    anyhow::ensure!(metadata.is_file(), "Source file is not a regular file.");
    let mut content = String::new();
    fs::File::open(path)?
        .take(TEXTAREA_MAX_BYTES as u64 + 1)
        .read_to_string(&mut content)?;
    anyhow::ensure!(
        content.len() <= TEXTAREA_MAX_BYTES,
        "Source file exceeds the editor limit."
    );
    Ok(content)
}

#[cfg(test)]
pub(crate) async fn load_recipe_editor_file(app: &mut App, path: PathBuf) {
    if let Some(Dialog::RecipeEditor(editor)) = app.active_dialog() {
        match read_editor_text(editor.context, &editor.root, &path) {
            Ok(content) => {
                let _ = update(app, Action::LoadRecipeEditorContent(content));
            }
            Err(error) => app.notification = Some(error.to_string()),
        }
    }
}

pub(crate) fn write_recipe_editor_file_atomically(
    root: &Path,
    path: &Path,
    content: &str,
    expected: TextAreaRevision,
) -> Result<()> {
    if content.len() > TEXTAREA_MAX_BYTES {
        anyhow::bail!("source file exceeds the {TEXTAREA_MAX_BYTES}-byte editor limit");
    }
    let canonical_root = root
        .canonicalize()
        .with_context(|| format!("could not resolve workspace root {}", root.display()))?;
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("could not inspect {}", path.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        anyhow::bail!("refusing to replace a symlink or non-regular workspace file");
    }
    let canonical_path = path
        .canonicalize()
        .with_context(|| format!("could not resolve {}", path.display()))?;
    if !canonical_path.starts_with(&canonical_root) {
        anyhow::bail!("refusing to save outside the Devtool workspace root");
    }
    let parent = canonical_path
        .parent()
        .context("workspace source file has no parent directory")?;
    // A short, private sibling works even for names at the filesystem limit.
    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("could not create temporary file in {}", parent.display()))?;
    temporary.write_all(content.as_bytes())?;
    temporary.as_file().sync_all()?;

    // A file can grow or be replaced while the editor is open. Check the
    // revision after staging the write, and bound the read even on a race.
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let source = options
        .open(&canonical_path)
        .with_context(|| format!("could not read {} before saving", canonical_path.display()))?;
    let latest = source.metadata()?;
    anyhow::ensure!(latest.is_file(), "source is no longer a regular file");
    let mut current = String::new();
    source
        .take(TEXTAREA_MAX_BYTES as u64 + 1)
        .read_to_string(&mut current)?;
    if current.len() > TEXTAREA_MAX_BYTES || TextAreaRevision::of(&current) != expected {
        anyhow::bail!(
            "the file changed on disk; reload it before saving to avoid overwriting external edits"
        );
    }
    temporary.as_file().set_permissions(latest.permissions())?;
    temporary.persist(&canonical_path).map_err(|e| e.error)?;
    if let Ok(directory) = fs::File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

pub(crate) fn write_editor_text(
    context: yoctui_model::SourceEditorContext,
    root: &Path,
    path: &Path,
    content: &str,
    expected: TextAreaRevision,
) -> Result<()> {
    if context != yoctui_model::SourceEditorContext::Recipe {
        hardware_io::text::validate_editor_path(context, root, path)?;
        anyhow::ensure!(
            yoctui_model::hardware_source_is_text(content),
            "Hardware binary/control data cannot be saved as text."
        );
    }
    write_recipe_editor_file_atomically(root, path, content, expected)
}

#[cfg(test)]
pub(crate) async fn save_recipe_editor_file(
    app: &mut App,
    root: PathBuf,
    path: PathBuf,
    content: String,
    expected: TextAreaRevision,
) {
    let context = app
        .active_dialog()
        .and_then(|dialog| match dialog {
            Dialog::RecipeEditor(editor) => Some(editor.context),
            _ => None,
        })
        .unwrap_or_default();
    let result = tokio::task::spawn_blocking(move || {
        write_editor_text(context, &root, &path, &content, expected)
    })
    .await;
    match result {
        Ok(Ok(())) => {
            let _ = update(app, Action::RecipeEditorSaved);
        }
        Ok(Err(error)) => app.notification = Some(format!("Could not save recipe file: {error}")),
        Err(error) => app.notification = Some(format!("Recipe file save failed: {error}")),
    }
}
