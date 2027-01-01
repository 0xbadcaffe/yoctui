//! Telemetry gauges.
use super::*;

pub(crate) fn format_bytes_pair_with(
    used: u64,
    total: u64,
    precision: usize,
    separator: &str,
) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut divisor = 1_u64;
    let mut unit = 0;
    while total / divisor >= 1024 && unit < UNITS.len() - 1 {
        let Some(next) = divisor.checked_mul(1024) else {
            break;
        };
        divisor = next;
        unit += 1;
    }
    if unit == 0 {
        format!("{used}{separator}{total} {}", UNITS[unit])
    } else {
        format!(
            "{:.precision$}{separator}{:.precision$} {}",
            used as f64 / divisor as f64,
            total as f64 / divisor as f64,
            UNITS[unit]
        )
    }
}

pub(crate) fn format_bytes_pair(used: u64, total: u64) -> String {
    format_bytes_pair_with(used, total, 1, "/")
}

pub(crate) fn disk_gauge_label(
    percent: u8,
    available: u64,
    total: u64,
    build_dir: &std::path::Path,
    width: u16,
) -> String {
    if width >= 52 {
        format!(
            "BUILD FS {percent:>3}% · {} free · {}",
            format_bytes_pair(available, total),
            build_dir.display()
        )
    } else if width >= 34 {
        format!(
            "BUILD FS {percent}% · {} free",
            format_bytes_pair(available, total)
        )
    } else if width >= 16 {
        format!("BUILD FS {percent}%")
    } else {
        format!("FS {percent}%")
    }
}

pub(crate) fn render_disk_gauge(frame: &mut Frame, app: &App, area: Rect) {
    if area.is_empty() {
        return;
    }
    let total = app.host_telemetry.disk_total_bytes;
    let available = app.host_telemetry.disk_available_bytes;
    let build_dir = app.workspace.build_dir.as_deref();
    if let (Some(percent), Some(total), Some(available), Some(build_dir)) = (
        utilization_percent(total, available),
        total,
        available,
        build_dir,
    ) {
        render_block_meter(
            frame,
            app,
            area,
            percent,
            resource_meter_label(
                disk_gauge_label(percent, available, total, build_dir, area.width),
                percent,
                RESOURCE_WARNING_PERCENT,
                area.width,
            ),
            telemetry_meter_style(app, percent),
            RESOURCE_WARNING_PERCENT,
        );
    } else {
        render_unavailable_meter(frame, app, area, "BUILD FS", "FS");
    }
}

pub(crate) fn format_rate(bytes_per_second: u64) -> String {
    format!("{}/s", format_bytes(bytes_per_second))
}
