//! Yazi negotiates graphics with the real terminal. The daemon keeps its
//! sessions alive while this foreground client yields the terminal.
use super::*;
use yoctui_model::HardwareDocument;

fn preview_path(document: &HardwareDocument, root: Option<&Path>) -> Result<PathBuf> {
    match document.kind {
        HardwareDocumentKind::Pdf => desktop::validated_pdf(document, root),
        HardwareDocumentKind::Raster | HardwareDocumentKind::Svg => {
            if let Some(root) = root {
                projects::validate_preview(root, &document.path)?;
            }
            validate_source(&document.path, document.kind)?;
            Ok(fs::canonicalize(&document.path)?)
        }
        _ => bail!("Select a PDF or image."),
    }
}

pub(crate) async fn preview_in_yazi(
    guard: &crate::TerminalGuard,
    document: HardwareDocument,
    root: Option<PathBuf>,
) -> Result<()> {
    let path = tokio::task::spawn_blocking(move || {
        if !program_exists("yazi") {
            bail!("Install yazi on the machine running this client. Enter still opens the default viewer.")
        }
        if document.kind == HardwareDocumentKind::Pdf && !program_exists("pdftoppm") {
            bail!("Install poppler-utils for Yazi's PDF previews.");
        }
        preview_path(&document, root.as_deref())
    })
    .await??;
    guard.suspend()?;
    // Chooser mode keeps Enter from invoking the desktop file association.
    // Pass one path argument, including spaces and shell metacharacters.
    let result = Command::new("yazi")
        .arg("--chooser-file=/dev/null")
        .arg("--")
        .arg(path)
        .kill_on_drop(true)
        .status()
        .await;
    guard
        .resume()
        .context("Restoring the terminal after Yazi")?;
    let status = result.context("Starting yazi")?;
    if !status.success() {
        bail!("Yazi exited with {status}.");
    }
    Ok(())
}
