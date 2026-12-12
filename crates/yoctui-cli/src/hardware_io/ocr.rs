//! Optional, client-local OCR. Never put a scan in the Hardware work queue:
//! navigation and opening another page must not wait for recognition.
use super::*;
use std::process::Stdio;
use tokio::io::AsyncReadExt;
use yoctui_model::HardwareOcr;

pub(super) struct Recognition {
    generation: u64,
    task: JoinHandle<Result<Vec<String>, HardwareOcr>>,
}

impl Drop for Recognition {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Recognition {
    pub(super) fn start(root: Option<PathBuf>, request: HardwareLoadRequest) -> Self {
        let generation = request.generation;
        let task = tokio::spawn(async move {
            if !program_exists("tesseract") {
                return Err(HardwareOcr::Missing);
            }
            // Skip intermediate pages when the reader is holding PgDn.
            tokio::time::sleep(Duration::from_millis(120)).await;
            let page = request.page;
            let path = request.document.path;
            match tokio::time::timeout(Duration::from_secs(12), recognize(root, path, page)).await {
                Ok(Ok(lines)) => Ok(lines),
                Ok(Err(error)) => {
                    tracing::debug!(%error, "Hardware PDF recognition failed");
                    Err(HardwareOcr::Failed)
                }
                Err(_) => Err(HardwareOcr::Failed),
            }
        });
        Self { generation, task }
    }

    pub(super) async fn poll(slot: &mut Option<Self>, app: &mut App) -> bool {
        let Some(work) = slot else {
            return false;
        };
        if !app.hardware.viewer.as_ref().is_some_and(|viewer| {
            viewer.generation == work.generation && viewer.pdf.ocr == HardwareOcr::Reading
        }) {
            *slot = None;
            return false;
        }
        if !work.task.is_finished() {
            return false;
        }
        let generation = work.generation;
        let result = (&mut work.task).await.unwrap_or(Err(HardwareOcr::Failed));
        *slot = None;
        let _ = yoctui_model::update(
            app,
            Action::Hardware(HardwareAction::PdfOcrFinished { generation, result }),
        );
        true
    }
}

async fn recognize(root: Option<PathBuf>, path: PathBuf, page: usize) -> Result<Vec<String>> {
    let path = tokio::task::spawn_blocking(move || -> Result<_> {
        if let Some(root) = root {
            projects::validate_preview(&root, &path)?;
        }
        validate_source(&path, HardwareDocumentKind::Pdf)?;
        Ok(path)
    })
    .await??;

    // Render one higher-resolution grayscale page directly to Tesseract, without
    // retaining the large bitmap in the UI or writing another copy to disk.
    let page = page.to_string();
    let mut poppler = Command::new("pdftoppm")
        .args([
            "-f",
            &page,
            "-l",
            &page,
            "-singlefile",
            "-gray",
            "-scale-to",
            "2000",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let image: Stdio = poppler
        .stdout
        .take()
        .context("missing PDF image pipe")?
        .try_into()?;
    let mut ocr = Command::new("tesseract")
        .args(["stdin", "stdout"])
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(image)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let output = ocr.stdout.take().context("missing OCR output pipe")?;
    let mut bytes = Vec::new();
    let read = async {
        output
            .take(MAX_HARDWARE_TEXT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .await?;
        if bytes.len() > MAX_HARDWARE_TEXT_BYTES {
            return Err(std::io::Error::other("OCR text exceeded the page limit"));
        }
        Ok(())
    };
    let (rendered, recognized, ()) = tokio::try_join!(poppler.wait(), ocr.wait(), read)?;
    anyhow::ensure!(rendered.success() && recognized.success(), "PDF OCR failed");
    Ok(readable_pdf_lines(std::str::from_utf8(&bytes)?))
}
