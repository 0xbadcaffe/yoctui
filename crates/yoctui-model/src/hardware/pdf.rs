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
    // A delayed recognition result must respect explicit view changes.
    pub(super) requested: Option<HardwarePresentation>,
}

impl HardwareViewerState {
    pub(super) fn prepare_pdf(&mut self, graphics: HardwareGraphicsCapability) -> bool {
        if self.document.kind != HardwareDocumentKind::Pdf
            || !matches!(self.preview, Some(HardwarePreview::Raster(_)))
        {
            return false;
        }
        self.choose_pdf_view(graphics);
        // A scanned page can still have selectable page numbers or bullets.
        if word_count(&self.searchable_text) < 3 {
            self.pdf.ocr = HardwareOcr::Reading;
            return true;
        }
        false
    }

    pub(super) fn finish_ocr(
        &mut self,
        graphics: HardwareGraphicsCapability,
        result: Result<Vec<String>, HardwareOcr>,
    ) {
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
        self.choose_pdf_view(graphics);
        self.rebuild_matches();
    }

    fn choose_pdf_view(&mut self, graphics: HardwareGraphicsCapability) {
        let text = !self.searchable_text.is_empty()
            && match self.pdf.requested {
                Some(requested) => requested == HardwarePresentation::Text,
                None => {
                    self.searching
                        || (matches!(
                            graphics,
                            HardwareGraphicsCapability::Unavailable
                                | HardwareGraphicsCapability::Octants
                        ) && self.zoom_percent == 100
                            && self.fit_width
                            && has_prose(&self.searchable_text))
                }
            };
        let view = if text {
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
            self.pdf.requested = Some(HardwarePresentation::Page);
            if self.presentation == HardwarePresentation::Text
                && matches!(self.preview, Some(HardwarePreview::Raster(_)))
            {
                self.presentation = HardwarePresentation::Page;
                self.pan_x = 0;
                self.pan_y = 0;
            }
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

// Prefer actual terminal glyphs for paragraphs. Keep diagrams, captions and
// sparse labels in their original layout, with the text available via v.
fn has_prose(lines: &[String]) -> bool {
    let mut words = 0;
    for line in lines {
        let count = line
            .split_whitespace()
            .filter(|word| word.chars().any(char::is_alphabetic))
            .take(20)
            .count();
        if count >= 5 {
            words += count;
            if words >= 20 {
                return true;
            }
        }
    }
    false
}
