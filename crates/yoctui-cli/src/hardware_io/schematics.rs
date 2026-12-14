use super::*;

pub(super) fn load_export(path: &Path, generation: u64) -> Result<HardwareAction> {
    // A sibling export is a user document. Route it through the same validated
    // desktop handoff as a PDF selected directly in the project tree.
    for extension in ["pdf", "PDF"] {
        let pdf = path.with_extension(extension);
        if pdf.try_exists()? {
            return Ok(HardwareAction::SchematicExport {
                generation,
                path: pdf,
            });
        }
    }
    let (text, source_error) = match bounded_source_text(path) {
        Ok(text) => (text, String::new()),
        Err(error) => (Vec::new(), format!(" Source preview unavailable: {error}")),
    };
    let limitation = format!(
        "Source only: native Altium/Xpedition rendering is unavailable. Export a same-stem PDF ({}) into this folder for graphical viewing.{source_error}",
        path.with_extension("pdf")
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    );
    Ok(HardwareAction::PreviewLoaded {
        generation,
        page_count: 1,
        preview: HardwarePreview::Text {
            lines: text.clone(),
            limitation: Some(limitation),
        },
        searchable_text: text,
    })
}
