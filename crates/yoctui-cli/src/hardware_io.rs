//! Bounded client-local Hardware browsing and document conversion.
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Output,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use std::io::Read;
use tokio::{process::Command, task::JoinHandle};
use yoctui_model::{
    Action, App, Effect, HardwareAction, HardwareBrowserEntry, HardwareDocumentKind,
    HardwareEffect, HardwareLoadRequest, HardwarePreview, HardwareRaster, HardwareRgb,
    MAX_HARDWARE_BROWSER_ENTRIES, MAX_HARDWARE_RASTER_EDGE, MAX_HARDWARE_RASTER_PIXELS,
    MAX_HARDWARE_TEXT_BYTES,
};
mod desktop;
mod pdf_layout;
mod projects;
mod schematics;
pub(crate) mod text;
use text::bounded_lines;

static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(1);
const DOCUMENT_TOOL_TIMEOUT: Duration = Duration::from_secs(30);

mod worker;
pub(crate) use worker::HardwareIo;

pub(crate) fn browse_directory(directory: &Path) -> Result<(PathBuf, Vec<HardwareBrowserEntry>)> {
    let directory = fs::canonicalize(directory)
        .with_context(|| format!("Could not open Hardware directory {}", directory.display()))?;
    if !fs::symlink_metadata(&directory)?.is_dir() {
        bail!(
            "Hardware browser path is not a directory: {}",
            directory.display()
        );
    }
    let mut entries = Vec::new();
    for child in fs::read_dir(&directory)? {
        let child = child?;
        let metadata = fs::symlink_metadata(child.path())?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        let path = child.path();
        let is_directory = metadata.is_dir();
        let kind = (!is_directory)
            .then(|| text::file_kind(&path, false))
            .flatten();
        if !is_directory && (!metadata.is_file() || kind.is_none()) {
            continue;
        }
        entries.push(HardwareBrowserEntry {
            name: child.file_name().to_string_lossy().into_owned(),
            path,
            is_directory,
            kind,
        });
        if entries.len() >= MAX_HARDWARE_BROWSER_ENTRIES {
            break;
        }
    }
    entries.sort_by_cached_key(|entry| (!entry.is_directory, entry.name.to_lowercase()));
    Ok((directory, entries))
}

async fn load_document(request: HardwareLoadRequest) -> Result<HardwareAction> {
    let generation = request.generation;
    let path = &request.document.path;
    validate_source(path, request.document.kind)?;
    let (page_count, preview, searchable_text) = match request.document.kind {
        HardwareDocumentKind::Text => {
            let path = request.document.path;
            let source =
                tokio::task::spawn_blocking(move || text::source_editor_content(&path)).await??;
            let searchable = bounded_lines(&source);
            (1, HardwarePreview::Source(source), searchable)
        }
        HardwareDocumentKind::Altium | HardwareDocumentKind::Expedition => {
            return schematics::load_export(path, generation);
        }
        HardwareDocumentKind::Pdf => {
            let path = tokio::task::spawn_blocking(move || {
                desktop::validated_pdf(&request.document, None)
            })
            .await??;
            if !program_exists("pdfinfo") || !program_exists("pdftoppm") {
                bail!(
                    "Install Poppler (pdfinfo and pdftoppm) for PDF previews or press o for the desktop reader."
                );
            }
            let pages = pdf_page_count(&path).await?.max(1);
            let page = request.page.clamp(1, pages);
            let (raster, text, positions) = tokio::join!(
                render_pdf_page(&path, page),
                pdf_text(&path, page),
                pdf_layout::positions(&path, page),
            );
            let mut raster = raster?;
            if let Some(tsv) = positions {
                raster.pdf_lines = pdf_layout::lines(&raster, &tsv);
            }
            (pages, HardwarePreview::Raster(raster.into()), text)
        }
        HardwareDocumentKind::Raster => {
            let raster = decode_raster(request.document.path).await?;
            (1, HardwarePreview::Raster(raster.into()), Vec::new())
        }
        HardwareDocumentKind::Kicad => {
            let text = bounded_source_text(path)?;
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("sch"))
                && !text
                    .first()
                    .is_some_and(|line| line.starts_with("EESchema Schematic File Version"))
            {
                return schematics::load_export(path, generation);
            }
            load_kicad(path, request.page, text).await?
        }
        HardwareDocumentKind::Svg => load_svg(path).await?,
    };
    Ok(HardwareAction::PreviewLoaded {
        generation,
        page_count,
        preview,
        searchable_text,
    })
}

fn validate_source(path: &Path, kind: HardwareDocumentKind) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("Hardware document is missing: {}", path.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        bail!("Hardware document must be a regular non-symlink file.");
    }
    if kind != HardwareDocumentKind::Text && HardwareDocumentKind::from_path(path) != Some(kind) {
        bail!("Hardware document extension changed or is unsupported.");
    }
    Ok(())
}

// A missing text layer (including scanned pages) must not prevent a preview.
async fn pdf_text(path: &Path, page: usize) -> Vec<String> {
    let page = OsString::from(page.to_string());
    let Ok(output) = run_command(
        "pdftotext",
        [
            "-layout".into(),
            "-f".into(),
            page.clone(),
            "-l".into(),
            page,
            path.as_os_str().to_owned(),
            "-".into(),
        ],
    )
    .await
    else {
        return Vec::new();
    };
    bounded_lines(&String::from_utf8_lossy(&output.stdout))
}

async fn pdf_page_count(path: &Path) -> Result<usize> {
    if !program_exists("pdfinfo") {
        return Ok(1);
    }
    let output = run_command("pdfinfo", [path.as_os_str()]).await?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines()
        .find_map(|line| line.strip_prefix("Pages:").map(str::trim))
        .ok_or_else(|| anyhow!("pdfinfo did not report a page count"))?
        .parse()
        .context("invalid PDF page count")
}

async fn render_pdf_page(path: &Path, page: usize) -> Result<HardwareRaster> {
    let directory = tempfile::tempdir()?;
    let prefix = directory.path().join("page");
    let output_path = prefix.with_extension("ppm");
    let page = page.to_string();
    let result = run_command(
        "pdftoppm",
        [
            OsString::from("-f"),
            OsString::from(&page),
            OsString::from("-l"),
            OsString::from(page),
            OsString::from("-singlefile"),
            OsString::from("-scale-to"),
            OsString::from(MAX_HARDWARE_RASTER_EDGE.to_string()),
            path.as_os_str().to_owned(),
            prefix.as_os_str().to_owned(),
        ],
    )
    .await;
    if let Err(error) = result {
        let _ = fs::remove_file(&output_path);
        return Err(error);
    }
    let decoded = decode_raster(output_path.clone()).await;
    let _ = fs::remove_file(output_path);
    decoded
}

async fn load_kicad(
    path: &Path,
    page: usize,
    text: Vec<String>,
) -> Result<(usize, HardwarePreview, Vec<String>)> {
    if program_exists("kicad-cli") && program_exists("pdftoppm") {
        let pdf = temporary_path("kicad").with_extension("pdf");
        let result = run_command(
            "kicad-cli",
            [
                OsString::from("sch"),
                OsString::from("export"),
                OsString::from("pdf"),
                OsString::from("--output"),
                pdf.as_os_str().to_owned(),
                path.as_os_str().to_owned(),
            ],
        )
        .await;
        if result.is_ok() {
            let pages = pdf_page_count(&pdf).await.unwrap_or(1).max(1);
            let rendered = render_pdf_page(&pdf, page.clamp(1, pages)).await;
            let _ = fs::remove_file(pdf);
            if let Ok(raster) = rendered {
                return Ok((pages, HardwarePreview::Raster(raster.into()), text));
            }
        } else {
            let _ = fs::remove_file(pdf);
        }
    }
    Ok((
        1,
        HardwarePreview::Text {
            lines: text.clone(),
            limitation: Some("Graphical schematics require kicad-cli and Poppler pdftoppm.".into()),
        },
        text,
    ))
}

async fn load_svg(path: &Path) -> Result<(usize, HardwarePreview, Vec<String>)> {
    let text = bounded_source_text(path)?;
    if program_exists("rsvg-convert") {
        let output = temporary_path("svg").with_extension("png");
        let converted = run_command(
            "rsvg-convert",
            [
                OsString::from("-w"),
                OsString::from(MAX_HARDWARE_RASTER_EDGE.to_string()),
                OsString::from("-h"),
                OsString::from(MAX_HARDWARE_RASTER_EDGE.to_string()),
                OsString::from("--keep-aspect-ratio"),
                OsString::from("-o"),
                output.as_os_str().to_owned(),
                path.as_os_str().to_owned(),
            ],
        )
        .await;
        if converted.is_ok() {
            let decoded = decode_raster(output.clone()).await;
            let _ = fs::remove_file(output);
            if let Ok(raster) = decoded {
                return Ok((1, HardwarePreview::Raster(raster.into()), text));
            }
        } else {
            let _ = fs::remove_file(output);
        }
    }
    Ok((
        1,
        HardwarePreview::Text {
            lines: text.clone(),
            limitation: Some(
                "SVG source preview; install rsvg-convert for graphical rendering.".into(),
            ),
        },
        text,
    ))
}

fn bounded_source_text(path: &Path) -> Result<Vec<String>> {
    let file = projects::regular_file(path)?;
    let metadata = file.metadata()?;
    if metadata.len() > MAX_HARDWARE_TEXT_BYTES as u64 {
        bail!("Hardware source text exceeds the 2 MiB preview limit.");
    }
    let mut text = String::new();
    file.take(MAX_HARDWARE_TEXT_BYTES as u64 + 1)
        .read_to_string(&mut text)
        .with_context(|| format!("Hardware source is not valid UTF-8: {}", path.display()))?;
    anyhow::ensure!(
        text.len() <= MAX_HARDWARE_TEXT_BYTES,
        "Hardware source text grew beyond the 2 MiB preview limit"
    );
    anyhow::ensure!(!text.contains('\0'), "binary source is not a text preview");
    Ok(bounded_lines(&text))
}

async fn decode_raster(path: PathBuf) -> Result<HardwareRaster> {
    tokio::task::spawn_blocking(move || {
        let image = image::ImageReader::open(&path)
            .with_context(|| format!("Could not open image {}", path.display()))?
            .with_guessed_format()?
            .decode()
            .with_context(|| format!("Could not decode image {}", path.display()))?;
        let image = if image.width() > MAX_HARDWARE_RASTER_EDGE
            || image.height() > MAX_HARDWARE_RASTER_EDGE
        {
            image.thumbnail(MAX_HARDWARE_RASTER_EDGE, MAX_HARDWARE_RASTER_EDGE)
        } else {
            image
        }
        .into_rgb8();
        let (width, height) = image.dimensions();
        let pixels = image
            .pixels()
            .map(|pixel| HardwareRgb {
                red: pixel[0],
                green: pixel[1],
                blue: pixel[2],
            })
            .collect::<Vec<_>>();
        if pixels.len() > MAX_HARDWARE_RASTER_PIXELS {
            bail!("Decoded image exceeds the Hardware raster limit.");
        }
        Ok(HardwareRaster {
            pdf_lines: Vec::new(),
            width: width as usize,
            height: height as usize,
            pixels,
        })
    })
    .await
    .context("image decoder worker failed")?
}

async fn run_command<I, S>(program: &str, arguments: I) -> Result<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env("LC_ALL", "C")
        .kill_on_drop(true);
    let output = tokio::time::timeout(DOCUMENT_TOOL_TIMEOUT, command.output())
        .await
        .with_context(|| format!("{program} timed out after 30 seconds"))??;
    if !output.status.success() {
        bail!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output)
}

fn program_exists(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|directory| directory.join(program).is_file())
    })
}

fn temporary_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "yoctui-{label}-{}-{}",
        std::process::id(),
        NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed)
    ))
}

#[cfg(test)]
#[path = "tests/hardware_io.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/hardware_project_previews.rs"]
mod project_preview_tests;

#[cfg(test)]
#[path = "tests/hardware_text.rs"]
mod text_tests;
