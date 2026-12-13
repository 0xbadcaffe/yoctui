use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HardwareOcr {
    #[default]
    Idle,
    Reading,
    Recognized,
    Missing,
    Failed,
    NoText,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HardwarePdfState {
    pub ocr: HardwareOcr,
    // Only an explicit toggle or search may replace the original PDF layout.
    pub(super) text_requested: bool,
}

impl HardwareViewerState {
    pub(super) fn prepare_pdf(&mut self) -> bool {
        if self.document.kind != HardwareDocumentKind::Pdf
            || !matches!(self.preview, Some(HardwarePreview::Raster(_)))
        {
            return false;
        }
        self.choose_pdf_view();
        // A scanned page can still have selectable page numbers or bullets.
        if word_count(&self.searchable_text) < 3 {
            self.pdf.ocr = HardwareOcr::Reading;
            return true;
        }
        false
    }

    pub(super) fn finish_ocr(&mut self, result: Result<Vec<String>, HardwareOcr>) {
        let mut text = match result {
            Ok(text) => text,
            Err(status) => {
                self.pdf.ocr = status;
                return;
            }
        };
        let mut bytes = 0usize;
        text.retain(|line| {
            bytes = bytes.saturating_add(line.len() + 1);
            bytes <= MAX_HARDWARE_TEXT_BYTES && hardware_source_is_text(line)
        });
        if word_count(&text) <= word_count(&self.searchable_text) {
            self.pdf.ocr = HardwareOcr::NoText;
            return;
        }
        self.pdf.ocr = HardwareOcr::Recognized;
        self.searchable_text = text;
        self.choose_pdf_view();
        self.rebuild_matches();
    }

    fn choose_pdf_view(&mut self) {
        let view = if self.pdf.text_requested && !self.searchable_text.is_empty() {
            HardwarePresentation::Text
        } else {
            HardwarePresentation::Page
        };
        if self.presentation != view {
            self.presentation = view;
            self.pan_x = 0;
            self.pan_y = 0;
        }
    }

    pub(super) fn show_pdf_page(&mut self) {
        if self.document.kind == HardwareDocumentKind::Pdf {
            self.pdf.text_requested = false;
            self.choose_pdf_view();
        }
    }
}

fn word_count(lines: &[String]) -> usize {
    lines
        .iter()
        .flat_map(|line| line.split_whitespace())
        .filter(|word| word.chars().filter(|c| c.is_alphabetic()).take(2).count() == 2)
        .take(3)
        .count()
}
