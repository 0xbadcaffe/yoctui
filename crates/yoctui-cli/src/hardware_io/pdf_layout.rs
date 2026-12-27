//! Optional Poppler line coordinates for text over the low-resolution page preview.
use super::*;
use std::{ops::Range, process::Stdio};
use tokio::io::AsyncReadExt;
use yoctui_model::HardwarePageLine;

pub(super) async fn positions(path: &Path, page: usize) -> Option<String> {
    // Old Poppler versions may lack -tsv. Keep the ordinary page and search layer.
    tokio::time::timeout(DOCUMENT_TOOL_TIMEOUT, async {
        let page = page.to_string();
        let mut child = Command::new("pdftotext")
            .args(["-tsv", "-enc", "UTF-8", "-f", &page, "-l", &page])
            .arg(path)
            .arg("-")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .ok()?;
        let mut data = String::new();
        child
            .stdout
            .take()?
            .take(MAX_HARDWARE_TEXT_BYTES as u64 + 1)
            .read_to_string(&mut data)
            .await
            .ok()?;
        if data.len() > MAX_HARDWARE_TEXT_BYTES || !child.wait().await.ok()?.success() {
            return None;
        }
        Some(data)
    })
    .await
    .ok()
    .flatten()
}

fn number(field: &str) -> Option<f64> {
    field
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.)
}

fn extent(start: &str, length: &str, scale: f64, size: usize) -> Option<Range<usize>> {
    let start = number(start)? * scale;
    let end = start + number(length)? * scale;
    (end > start && end <= size as f64 + 1.)
        .then_some(start.floor() as usize..(end.ceil() as usize).min(size))
}

pub(super) fn lines(raster: &HardwareRaster, tsv: &str) -> Vec<HardwarePageLine> {
    let mut lines = Vec::new();
    let mut scale = None;
    let mut current: Option<HardwarePageLine> = None;
    for row in tsv.lines() {
        let fields: Vec<_> = row.splitn(12, '\t').collect();
        if fields.len() != 12 {
            continue;
        }
        if fields[0] == "5" {
            if let Some(line) = current.as_mut() {
                if !line.text.is_empty() {
                    line.text.push(' ');
                }
                line.text
                    .extend(fields[11].chars().filter(|c| !c.is_control()));
            }
            continue;
        }
        if let Some(line) = current.take().filter(|l| !l.text.is_empty()) {
            lines.push(line);
            if lines.len() == 2048 {
                return lines;
            }
        }
        if fields[0] == "1" {
            let (Some(w), Some(h)) = (number(fields[8]), number(fields[9])) else {
                break;
            };
            if w < 1. || h < 1. {
                break;
            }
            scale = Some((raster.width as f64 / w, raster.height as f64 / h));
        } else if fields[0] == "4"
            && let Some((sx, sy)) = scale
        {
            let Some(x) = extent(fields[6], fields[8], sx, raster.width) else {
                continue;
            };
            let Some(y) = extent(fields[7], fields[9], sy, raster.height) else {
                continue;
            };
            if let Some((paper, ink)) = colors(raster, &x, &y) {
                current = Some(HardwarePageLine {
                    x,
                    y,
                    paper,
                    ink,
                    text: String::new(),
                });
            }
        }
    }
    if let Some(line) = current.filter(|l| !l.text.is_empty()) {
        lines.push(line);
    }
    lines
}

// Sample the actual page colors, including light text on a dark table heading.
// Leave photographs and nonuniform diagram backgrounds untouched.
fn colors(
    raster: &HardwareRaster,
    x: &Range<usize>,
    y: &Range<usize>,
) -> Option<(HardwareRgb, HardwareRgb)> {
    let mut samples = Vec::new();
    for row in y.clone().step_by(y.len().div_ceil(12).max(1)) {
        for col in x.clone().step_by(x.len().div_ceil(64).max(1)) {
            samples.push(raster.pixels[row * raster.width + col]);
        }
    }
    if samples.len() < 8 {
        return None;
    }
    let luma =
        |p: &HardwareRgb| (3 * i32::from(p.red) + 6 * i32::from(p.green) + i32::from(p.blue)) / 10;
    samples.sort_unstable_by_key(luma);
    let paper = samples[samples.len() / 2];
    let contrast = |p: &HardwareRgb| (luma(p) - luma(&paper)).abs();
    if samples.iter().filter(|p| contrast(p) <= 12).count() * 2 < samples.len() {
        return None;
    }
    let margin = samples.len() / 50;
    let ink = [samples[margin], samples[samples.len() - 1 - margin]]
        .into_iter()
        .max_by_key(contrast)?;
    (contrast(&ink) >= 64).then_some((paper, ink))
}
