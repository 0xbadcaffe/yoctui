//! Responsive Miller columns over BitBake's device-tree inventory.
use super::*;
use yoctui_model::{DeviceTreeEntry, DeviceTreeIndex};

fn name(entry: &DeviceTreeEntry) -> String {
    let path = &entry.path;
    let mut text = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    if entry.file.is_none() {
        text.push('/');
    }
    text
}

fn column(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    tree: &DeviceTreeIndex,
    dir: &DeviceTreeEntry,
    selection: Option<usize>,
    title: &str,
) {
    let palette = ThemePalette::for_app(app);
    let block = Block::bordered()
        .border_style(palette.role(
            if selection.is_some() {
                palette.focused_border
            } else {
                palette.inactive_border
            },
            Modifier::empty(),
        ))
        .title(title);
    let inner = block.inner(area);
    let children = tree.children(dir);
    let visible = usize::from(inner.height);
    let scroll = yoctui_model::file_browser_scroll(selection.unwrap_or(0), visible, children.len());
    let rows = children
        .enumerate()
        .skip(scroll.offset)
        .take(visible)
        .map(|(i, entry)| {
            let style = if Some(i) == selection {
                palette.selected()
            } else if entry.file.is_none() {
                palette.role(palette.accent, Modifier::BOLD)
            } else {
                Style::default()
            };
            Line::styled(
                format!(
                    "{} {}",
                    if Some(i) == selection { ">" } else { " " },
                    name(entry)
                ),
                style,
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(rows).block(block), area);
}

pub(super) fn render(frame: &mut Frame, app: &App, workbench: &PlatformWorkbench, area: Rect) {
    let tree = &workbench.tree;
    let Some(dir) = tree.current() else { return };
    let selection = workbench.device_tree_selection;
    let Some(item) = tree.selected(selection) else {
        return;
    };
    let palette = ThemePalette::for_app(app);
    let [trail, body, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    let trail_path = if dir.path.as_os_str().is_empty() {
        "Provider roots".to_owned()
    } else {
        dir.path.display().to_string()
    };
    frame.render_widget(
        Paragraph::new(Line::styled(
            trail_path,
            palette.role(palette.informational, Modifier::empty()),
        ))
        .scroll((
            0,
            dir.path
                .to_string_lossy()
                .chars()
                .count()
                .saturating_sub(trail.width as usize) as u16,
        )),
        trail,
    );
    let parent = tree.parent().filter(|_| body.width >= 98);
    let [left, main, preview] = Layout::horizontal([
        Constraint::Length(if parent.is_some() {
            (body.width / 5).min(32)
        } else {
            0
        }),
        Constraint::Min(1),
        Constraint::Length(if body.width >= 61 {
            (body.width * 2 / 5).min(60)
        } else {
            0
        }),
    ])
    .areas(body);
    if let Some(parent) = parent {
        let index = tree.children(parent).position(|n| std::ptr::eq(n, dir));
        column(frame, app, left, tree, parent, index, " Parent ");
    }
    column(
        frame,
        app,
        main,
        tree,
        dir,
        Some(selection),
        &format!(" Browse {}/{} ", selection + 1, tree.children(dir).len()),
    );
    let action = if let Some(file) = workbench.selected_file() {
        let action = if file.kind.is_text() {
            "Enter Edit"
        } else {
            "Enter Decompile"
        };
        let rows = vec![
            Line::styled(name(item), palette.role(palette.heading, Modifier::BOLD)),
            Line::from(format!(
                "{}   {}",
                file.kind.label(),
                format_bytes(file.size_bytes)
            )),
            Line::default(),
            Line::styled(action, palette.role(palette.success, Modifier::BOLD)),
            Line::from(file.path.display().to_string()),
        ];
        frame.render_widget(
            Paragraph::new(rows)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(" File ")),
            preview,
        );
        action
    } else {
        column(
            frame,
            app,
            preview,
            tree,
            item,
            None,
            &format!(" Inside · {} ", tree.children(item).len()),
        );
        "Enter Open"
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" h Parent  l Open ", palette.selected()),
            Span::styled(
                format!(" {action}  "),
                palette.role(palette.success, Modifier::BOLD),
            ),
            Span::raw("j/k Move  c Compile  d Decompile  r Refresh"),
        ])),
        keys,
    );
}
