//! Shared rootfs chart geometry for rendering and pointer input.
use crate::mouse::MouseRect;
use crate::{MouseInput, MouseKind};
use std::ops::Range;
use yoctui_model::{
    Action, App, ChartPreference, ImagesView, ROOTFS_PIE_SLICES, Screen, SymbolPreference, Theme,
};

#[derive(Clone, Copy)]
pub struct RootfsChartLayout {
    pub chart_width: u16,
    pub chart_height: u16,
    pub table_height: u16,
    pub selection_height: u16,
}

pub fn rootfs_chart_layout(app: &App, width: u16, height: u16) -> Option<RootfsChartLayout> {
    if width < 56
        || height < 28
        || !app.color_enabled
        || app.theme == Theme::Monochrome
        || app.preferences.symbols != SymbolPreference::Unicode
        || app.preferences.charts != ChartPreference::Automatic
    {
        return None;
    }
    if width < 70 {
        return Some(RootfsChartLayout {
            chart_width: width,
            chart_height: 9,
            table_height: 11,
            selection_height: 5,
        });
    }
    let selection_height = if height >= 36 { 11 } else { 9 };
    let filesystem_height = if height >= 36 { 7 } else { 6 };
    let chart_height = height
        .saturating_mul(52)
        .div_ceil(100)
        .clamp(12, 24)
        .min(height - selection_height - filesystem_height);
    Some(RootfsChartLayout {
        chart_width: ((u32::from(width) * 55 + 50) / 100) as u16,
        chart_height,
        table_height: chart_height,
        selection_height,
    })
}

pub fn rootfs_chart_inset(app: &App, chart_height: u16) -> u16 {
    if app.reduced_motion || !app.rootfs_package_drilled {
        return 0;
    }
    u16::from(app.rootfs_pie_frames.saturating_sub(3)).min(chart_height.saturating_sub(5) / 2)
}

pub fn rootfs_package_pie_page(selected: usize, count: usize) -> Range<usize> {
    if count <= ROOTFS_PIE_SLICES {
        return 0..count;
    }
    let per_page = ROOTFS_PIE_SLICES - 1;
    let start = selected.min(count - 1) / per_page * per_page;
    start..(start + per_page).min(count)
}

pub(crate) fn rootfs_chart_click(
    app: &App,
    mut area: MouseRect,
    mouse: MouseInput,
) -> Option<Action> {
    if app.screen != Screen::Images
        || app.images_view != ImagesView::RootfsPackages
        || mouse.kind != MouseKind::Down
    {
        return None;
    }
    if app.offline_notice().is_some() {
        area.y = area.y.saturating_add(2);
        area.height = area.height.saturating_sub(2);
    }
    let body = MouseRect {
        x: area.x + 1,
        y: area.y + 2,
        width: area.width.saturating_sub(2),
        height: area.height.saturating_sub(3),
    };
    let layout = rootfs_chart_layout(app, body.width, body.height)?;
    let composition = app.rootfs_composition.composition()?;
    let inventory = composition.package_inventory()?;
    let groups = inventory.grouped(ROOTFS_PIE_SLICES);
    if groups.iter().all(|group| group.installed_size_bytes == 0) {
        return None;
    }
    let selected_group = groups
        .iter()
        .position(|group| Some(&group.identity) == app.rootfs_group_selection.as_ref());
    let mut weights = Vec::with_capacity(ROOTFS_PIE_SLICES);
    let mut current = selected_group.unwrap_or(0);
    let mut page = 0..groups.len();
    let mut count = groups.len();
    if app.rootfs_package_drilled {
        let group = groups.get(selected_group?)?;
        let packages = inventory.packages_in_group(group);
        current = packages
            .iter()
            .position(|package| Some(&package.identity) == app.rootfs_package_selection.as_ref())
            .unwrap_or(0);
        count = packages.len();
        page = rootfs_package_pie_page(current, count);
        weights.extend(
            packages[page.clone()]
                .iter()
                .map(|package| package.installed_size_bytes),
        );
        if count > page.len() {
            let shown = weights
                .iter()
                .fold(0u64, |sum, weight| sum.saturating_add(*weight));
            weights.push(group.installed_size_bytes.saturating_sub(shown));
        }
    } else {
        weights.extend(groups.iter().map(|group| group.installed_size_bytes));
    }
    let inset = rootfs_chart_inset(app, layout.chart_height);
    let pie = MouseRect {
        x: body.x + 1 + inset * 2,
        y: body.y + 1 + inset,
        width: layout.chart_width.saturating_sub(2 + inset * 4),
        height: layout.chart_height.saturating_sub(2 + inset * 2),
    };
    let table = if layout.chart_width == body.width {
        MouseRect {
            y: body.y + layout.chart_height,
            height: layout.table_height,
            ..body
        }
    } else {
        MouseRect {
            x: body.x + layout.chart_width,
            width: body.width - layout.chart_width,
            height: layout.table_height,
            ..body
        }
    };
    let index = if table.contains(mouse) {
        if mouse.row == table.bottom() - 1
            || mouse.column == table.x
            || mouse.column == table.right() - 1
        {
            return None;
        }
        usize::from(mouse.row.checked_sub(table.y + 2)?)
    } else {
        pie_slice_at(pie, mouse, &weights)?
    };
    if index >= weights.len() {
        return None;
    }
    if app.rootfs_package_drilled {
        let next = if index < page.len() {
            page.start + index
        } else {
            page.end % count
        };
        Some(Action::SelectRootfsPackage {
            delta: next as isize - current as isize,
        })
    } else if selected_group == Some(index) {
        Some(Action::ZoomRootfsGroup)
    } else {
        Some(Action::SelectRootfsGroup {
            delta: index as isize - current as isize,
        })
    }
}

fn pie_slice_at(pie: MouseRect, mouse: MouseInput, weights: &[u64]) -> Option<usize> {
    if !pie.contains(mouse) {
        return None;
    }
    let center_x = i32::from(pie.width / 2) * 2;
    let center_y = i32::from(pie.height / 2) * 4;
    let radius = (center_x.min(center_y) - 2).max(0);
    let total = weights.iter().map(|value| *value as f64).sum::<f64>();
    if total == 0.0 {
        return None;
    }
    let mut dots = [0; ROOTFS_PIE_SLICES];
    for column in 0..2 {
        for row in 0..4 {
            let x = i32::from(mouse.column - pie.x) * 2 + column - center_x;
            let y = i32::from(mouse.row - pie.y) * 4 + row - center_y;
            if f64::from(x).hypot(f64::from(y)) > f64::from(radius) {
                continue;
            }
            let offset = (f64::from(y).atan2(f64::from(x)) + std::f64::consts::FRAC_PI_2)
                .rem_euclid(std::f64::consts::TAU)
                / std::f64::consts::TAU
                * total;
            let mut end = 0.0;
            if let Some(index) = weights.iter().position(|value| {
                end += *value as f64;
                offset < end
            }) {
                dots[index] += 1;
            }
        }
    }
    dots.into_iter()
        .enumerate()
        .max_by_key(|(_, count)| *count)
        .and_then(|(index, count)| (count > 0).then_some(index))
}
