//! Shared rootfs chart geometry for rendering and pointer input.
use crate::mouse::MouseRect;
use crate::{MouseInput, MouseKind};
use std::ops::Range;
use yoctui_model::{
    Action, App, ChartPreference, ImagesView, ROOTFS_PIE_SLICES, RootfsGroupIdentity,
    RootfsGroupRow, RootfsPackageInventory, Screen, SymbolPreference, Theme,
};

mod geometry;
pub use geometry::RootfsPieGeometry;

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
        chart_width: (width / 2).min(width.saturating_sub(46).max(30)),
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

/// One page of the installed-byte breakdown. Both the legend and hit testing
/// use the same ordering, including the drillable tail of a large category.
pub struct RootfsPie<'a> {
    pub slices: Vec<RootfsSlice<'a>>,
    pub selected: usize,
    pub page: Range<usize>,
    pub count: usize,
    pub total: u64,
    pub group: Option<&'a RootfsGroupRow>,
}

pub struct RootfsSlice<'a> {
    pub name: &'a str,
    pub bytes: u64,
    pub packages: u64,
}

impl<'a> RootfsPie<'a> {
    pub fn new(
        app: &App,
        inventory: &'a RootfsPackageInventory,
        groups: &'a [RootfsGroupRow],
        compact_height: Option<u16>,
    ) -> Self {
        let selected = groups
            .iter()
            .position(|group| Some(&group.identity) == app.rootfs_group_selection.as_ref())
            .unwrap_or(0);
        let Some(group) = groups.get(selected).filter(|_| app.rootfs_package_drilled) else {
            return Self {
                slices: groups
                    .iter()
                    .map(|group| RootfsSlice {
                        name: match &group.identity {
                            RootfsGroupIdentity::Category(name) => name,
                            RootfsGroupIdentity::Other => "Other",
                        },
                        bytes: group.installed_size_bytes,
                        packages: group.package_count,
                    })
                    .collect(),
                selected,
                page: 0..groups.len(),
                count: groups.len(),
                total: groups
                    .iter()
                    .fold(0u64, |n, g| n.saturating_add(g.installed_size_bytes)),
                group: None,
            };
        };
        let packages = inventory.packages_in_group(group);
        let current = packages
            .iter()
            .position(|p| Some(&p.identity) == app.rootfs_package_selection.as_ref())
            .unwrap_or(0);
        let count = packages.len();
        let page = match compact_height {
            Some(height) => yoctui_model::centered_viewport_range(
                Some(current),
                count,
                usize::from(height.saturating_sub(3)),
            ),
            None => rootfs_package_pie_page(current, count),
        };
        let mut slices: Vec<_> = packages[page.clone()]
            .iter()
            .map(|p| RootfsSlice {
                name: &p.identity.name,
                bytes: p.installed_size_bytes,
                packages: 1,
            })
            .collect();
        if compact_height.is_none() && page.end < count {
            let tail = &packages[page.end..];
            slices.push(RootfsSlice {
                name: "Other packages",
                bytes: tail
                    .iter()
                    .fold(0u64, |n, p| n.saturating_add(p.installed_size_bytes)),
                packages: tail.len() as u64,
            });
        }
        // A deeper pie expands only the previous Other slice. A scrolling
        // text table always reports percentages against the entire category.
        let total = if compact_height.is_some() {
            group.installed_size_bytes
        } else {
            slices.iter().fold(0u64, |n, s| n.saturating_add(s.bytes))
        };
        Self {
            slices,
            selected: current.saturating_sub(page.start),
            page,
            count,
            total,
            group: Some(group),
        }
    }

    fn select(&self, index: usize) -> Option<Action> {
        self.slices.get(index)?;
        let delta = index as isize - self.selected as isize;
        Some(if self.group.is_some() {
            Action::SelectRootfsPackage { delta }
        } else if delta == 0 {
            Action::ZoomRootfsGroup
        } else {
            Action::SelectRootfsGroup { delta }
        })
    }
}

pub fn rootfs_compact_group_height(height: u16, count: usize) -> u16 {
    (height.saturating_sub(4) / 2)
        .min(count.saturating_add(1) as u16)
        .max(2)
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
    if !body.contains(mouse) {
        return None;
    }
    let inventory = app.rootfs_composition.composition()?.package_inventory()?;
    let groups = inventory.grouped(ROOTFS_PIE_SLICES);
    let layout = rootfs_chart_layout(app, body.width, body.height)
        .filter(|_| groups.iter().any(|group| group.installed_size_bytes > 0));
    let data = RootfsPie::new(
        app,
        inventory,
        &groups,
        layout.is_none().then_some(body.height),
    );
    let Some(layout) = layout else {
        if data.group.is_some() {
            return data.select(usize::from(mouse.row.checked_sub(body.y + 2)?));
        }
        let height = rootfs_compact_group_height(body.height, groups.len());
        let visible = yoctui_model::centered_viewport_range(
            Some(data.selected),
            groups.len(),
            usize::from(height - 1),
        );
        return data.select(
            visible
                .into_iter()
                .nth(usize::from(mouse.row.checked_sub(body.y + 3)?))?,
        );
    };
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
    if table.contains(mouse) {
        if mouse.row == table.bottom() - 1
            || mouse.column == table.x
            || mouse.column == table.right() - 1
        {
            return None;
        }
        return data.select(usize::from(mouse.row.checked_sub(table.y + 2)?));
    }
    if data.total == 0 || !pie.contains(mouse) {
        return None;
    }
    let geometry = RootfsPieGeometry::new(&data, pie.width, pie.height);
    let (x, y) = (mouse.column - pie.x, mouse.row - pie.y);
    if let Some((index, _)) = geometry.cell(x, y) {
        return data.select(index);
    }
    if geometry.center_contains(x, y) {
        return Some(if data.group.is_some() {
            Action::CloseRootfsGroup
        } else {
            Action::ZoomRootfsGroup
        });
    }
    None
}
