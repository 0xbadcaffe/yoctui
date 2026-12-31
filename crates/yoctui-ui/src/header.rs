//! Header.
use super::*;

include!("header/fitting.rs");
include!("header/context.rs");
include!("header/workspace_tabs.rs");

pub(crate) fn daemon_status_label(status: yoctui_model::ClientReplicaStatus) -> &'static str {
    match status {
        yoctui_model::ClientReplicaStatus::Disconnected => "Disconnected",
        yoctui_model::ClientReplicaStatus::Synchronizing => "Syncing",
        yoctui_model::ClientReplicaStatus::Current => "Connected",
        yoctui_model::ClientReplicaStatus::Stale => "Stale",
    }
}

pub(crate) fn daemon_lifecycle_label(
    lifecycle: yoctui_model::ClientDaemonLifecycle,
) -> &'static str {
    match lifecycle {
        yoctui_model::ClientDaemonLifecycle::Disconnected => "Disconnected",
        yoctui_model::ClientDaemonLifecycle::Connecting => "Connecting",
        yoctui_model::ClientDaemonLifecycle::Running => "Running",
        yoctui_model::ClientDaemonLifecycle::Stopping => "Stopping",
        yoctui_model::ClientDaemonLifecycle::Exited => "Exited",
        yoctui_model::ClientDaemonLifecycle::Cancelled => "Cancelled",
        yoctui_model::ClientDaemonLifecycle::Failed => "Failed",
        yoctui_model::ClientDaemonLifecycle::Lost => "Lost",
    }
}

pub(crate) fn daemon_status_tone(status: yoctui_model::ClientReplicaStatus) -> StatusTone {
    match status {
        yoctui_model::ClientReplicaStatus::Disconnected => StatusTone::Error,
        yoctui_model::ClientReplicaStatus::Synchronizing => StatusTone::Pending,
        yoctui_model::ClientReplicaStatus::Current => StatusTone::Success,
        yoctui_model::ClientReplicaStatus::Stale => StatusTone::Warning,
    }
}

pub(crate) fn daemon_lifecycle_tone(lifecycle: yoctui_model::ClientDaemonLifecycle) -> StatusTone {
    match lifecycle {
        yoctui_model::ClientDaemonLifecycle::Running => StatusTone::Success,
        yoctui_model::ClientDaemonLifecycle::Connecting
        | yoctui_model::ClientDaemonLifecycle::Stopping => StatusTone::Pending,
        yoctui_model::ClientDaemonLifecycle::Failed | yoctui_model::ClientDaemonLifecycle::Lost => {
            StatusTone::Error
        }
        yoctui_model::ClientDaemonLifecycle::Disconnected
        | yoctui_model::ClientDaemonLifecycle::Exited
        | yoctui_model::ClientDaemonLifecycle::Cancelled => StatusTone::Disabled,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeaderMode {
    Full,
    Wide,
    Medium,
    Narrow,
}

pub(crate) fn header_mode(width: u16) -> HeaderMode {
    match width {
        180.. => HeaderMode::Full,
        130..=179 => HeaderMode::Wide,
        100..=129 => HeaderMode::Medium,
        _ => HeaderMode::Narrow,
    }
}

pub(crate) fn header_project_identity(app: &App) -> String {
    app.workspace
        .source_dir
        .as_deref()
        .or(app.workspace.build_dir.as_deref())
        .map(|path| {
            path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into(),
            )
        })
        .unwrap_or_else(|| "unavailable".into())
}

fn header_separator(palette: &ThemePalette) -> Span<'static> {
    Span::styled(" · ", palette.role(palette.disabled, Modifier::DIM))
}

fn header_field(
    palette: &ThemePalette,
    label: &'static str,
    value: String,
    value_style: Style,
) -> [Span<'static>; 2] {
    [
        Span::styled(label, palette.role(palette.muted, Modifier::DIM)),
        Span::styled(value, value_style),
    ]
}

pub(crate) fn workbench_header(frame: &mut Frame, app: &App, area: Rect, now: SystemTime) {
    let palette = ThemePalette::for_app(app);
    let block = Block::default()
        .borders(if area.height >= 5 {
            Borders::ALL
        } else {
            Borders::TOP | Borders::LEFT | Borders::RIGHT
        })
        .border_type(crate::terminal_workspace::workbench_border_type(app))
        .style(palette.surface())
        .border_style(Style::default().fg(palette.inactive_border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    if area.height >= 5 {
        render_workspace_tabs(
            frame,
            app,
            Rect::new(inner.x, area.y, inner.width, 1),
            &palette,
        );
    }

    let identity = Rect { height: 1, ..inner };
    render_header_identity(frame, app, identity, now, &palette);
    if inner.height >= 2 {
        let status_row = Rect {
            y: identity.bottom(),
            ..identity
        };
        let lower_edge = (area.height >= 5).then(|| inner.bottom());
        let operation_width = crate::operation_progress_render::status_width(app, status_row.width);
        let width = status_row.width - operation_width;
        render_header_status(
            frame,
            app,
            Rect {
                width,
                ..status_row
            },
            lower_edge,
            &palette,
        );
        if operation_width > 0 {
            crate::operation_progress_render::status(
                frame,
                app,
                Rect::new(status_row.x + width, status_row.y, operation_width, 1),
                &palette,
            );
        }
    }
    if inner.height >= 3 {
        let build_row = Rect {
            y: identity.y + 2,
            ..identity
        };
        render_build_context(frame, app, build_row, now, &palette);
    }
}

fn render_header_identity(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    now: SystemTime,
    palette: &ThemePalette,
) {
    let mode = header_mode(area.width.saturating_add(2));
    let wide = matches!(mode, HeaderMode::Full | HeaderMode::Wide);
    let brand = Span::styled(
        format!(" yoctui v{} ", env!("CARGO_PKG_VERSION")),
        palette.selected().add_modifier(Modifier::BOLD),
    );
    let clock = if mode == HeaderMode::Narrow {
        local_clock_text(now)
    } else {
        clock_label(now)
    };
    let mut right = Vec::new();
    if mode == HeaderMode::Narrow {
        right.push(Span::styled(header_workspace_name(app), palette.selected()));
        right.push(header_separator(palette));
    }
    right.push(Span::styled(
        clock,
        palette.role(palette.primary_foreground, Modifier::BOLD),
    ));
    let right = Line::from(right);
    let width = usize::from(area.width).saturating_sub(right.width() + 2);
    let fields = [
        (
            if wide { "Project: " } else { "P:" },
            header_project_identity(app),
        ),
        (
            if wide { "Machine: " } else { "M:" },
            app.workspace
                .variables
                .get("MACHINE")
                .cloned()
                .unwrap_or_else(|| "--".into()),
        ),
    ];
    let label_cost = fields
        .iter()
        .map(|(label, _)| 3 + label.len())
        .sum::<usize>();
    let [project_width, machine_width] =
        header_value_widths(&fields, width.saturating_sub(brand.width() + label_cost));
    let identity_style = palette.role(palette.informational, Modifier::BOLD);
    let mut left = vec![brand];
    for ((label, value), value_width) in fields.into_iter().zip([project_width, machine_width]) {
        left.push(header_separator(palette));
        left.extend(header_field(
            palette,
            label,
            bounded_cell_text(&value, value_width),
            identity_style,
        ));
    }
    if mode == HeaderMode::Full
        && let Some(distro) = app.workspace.variables.get("DISTRO")
        && left.iter().map(Span::width).sum::<usize>() + 11 + Span::raw(distro.as_str()).width()
            <= width
    {
        left.push(header_separator(palette));
        left.extend(header_field(
            palette,
            "Distro: ",
            distro.clone(),
            identity_style,
        ));
    }
    if let Some(git) = app.source_git_status.label()
        && left.iter().map(Span::width).sum::<usize>() + 3 + Span::raw(git.as_str()).width()
            <= width
    {
        left.push(header_separator(palette));
        left.push(Span::styled(
            git,
            palette.role(palette.muted, Modifier::DIM),
        ));
    }
    frame.render_widget(Block::default().style(palette.title_strip()), area);
    render_header_columns(frame, area, left, right);
}

fn render_header_columns(
    frame: &mut Frame,
    area: Rect,
    left: Vec<Span<'static>>,
    right: Line<'static>,
) {
    let right_width = right.width().min(usize::from(area.width)) as u16;
    let columns =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(right_width)]).split(area);
    frame.render_widget(
        Line::from(fit_header_spans(left, columns[0].width)),
        columns[0],
    );
    frame.render_widget(right, columns[1]);
}

fn render_header_status(
    frame: &mut Frame,
    app: &App,
    row: Rect,
    lower_edge: Option<u16>,
    palette: &ThemePalette,
) {
    let tone = daemon_status_tone(app.daemon.status);
    let mut status = vec![
        Span::styled("Daemon: ", palette.role(palette.muted, Modifier::DIM)),
        status_label(
            tone,
            format!(
                "{}/{}",
                daemon_status_label(app.daemon.status),
                app.client_access_origin.label()
            ),
            status_tone_style(palette, tone),
        ),
        header_separator(palette),
    ];
    let connecting = app.daemon.bitbake == yoctui_model::ClientDaemonLifecycle::Connecting
        && app.daemon.status == yoctui_model::ClientReplicaStatus::Current
        && app.notification.is_none()
        && app
            .active_dialog()
            .is_none_or(|dialog| !dialog.is_confirmation());
    if let Some(activity) = header_activity_line(app, palette) {
        if connecting {
            status.extend(activity.spans);
        } else {
            status.extend(header_bitbake_line(app, palette).spans);
            let width_left =
                usize::from(row.width).saturating_sub(status.iter().map(Span::width).sum());
            if activity.width() + 3 <= width_left || lower_edge.is_none() {
                status.push(header_separator(palette));
                status.extend(activity.spans);
            } else if let Some(y) = lower_edge {
                let area = Rect::new(row.x, y, row.width, 1);
                frame.render_widget(
                    Paragraph::new(Line::from(fit_header_spans(activity.spans, row.width)))
                        .style(palette.surface()),
                    area,
                );
            }
        }
    } else {
        status.extend(header_bitbake_line(app, palette).spans);
    }
    frame.render_widget(Line::from(fit_header_spans(status, row.width)), row);
}

pub(crate) fn clock_text(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
        % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub(crate) fn clock_label(now: SystemTime) -> String {
    format!("Local {}", local_clock_text(now))
}

#[cfg(test)]
pub(crate) fn local_clock_text(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
        % 86_400;
    format!("{:02}:{:02}", seconds / 3_600, seconds / 60 % 60)
}

#[cfg(not(test))]
pub(crate) fn local_clock_text(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let timestamp = libc::time_t::try_from(seconds).unwrap_or(libc::time_t::MAX);
    // SAFETY: `libc::tm` is a C data struct that permits all-zero initialization.
    let mut local = unsafe { std::mem::zeroed::<libc::tm>() };
    // SAFETY: both pointers are valid for the duration of this call.
    let result = unsafe { libc::localtime_r(&timestamp, &mut local) };
    if result.is_null() {
        return "--:--".into();
    }
    format!("{:02}:{:02}", local.tm_hour, local.tm_min)
}

fn header_activity_line(app: &App, palette: &ThemePalette) -> Option<Line<'static>> {
    if let Some(status) = app.transient_status() {
        let tone = transient_status_tone(status.kind);
        let style = status_tone_style(palette, tone).add_modifier(Modifier::BOLD);
        let text = status.text.split_whitespace().collect::<Vec<_>>().join(" ");
        let span = match status.kind {
            TransientStatusKind::Activity => {
                Span::styled(format!("{} {text}", task_activity(app, None)), style)
            }
            TransientStatusKind::Notification => Span::styled(text, style),
            _ => status_label(tone, text, style),
        };
        return Some(Line::from(span));
    }
    let label = match app.daemon.metadata {
        yoctui_model::ClientMetadataStatus::Connecting => "Connecting to BitBake",
        yoctui_model::ClientMetadataStatus::Loading => "Loading recipes",
        _ => return None,
    };
    Some(Line::styled(
        format!("{} {label}", task_activity(app, None)),
        palette.role(palette.informational, Modifier::BOLD),
    ))
}

fn header_bitbake_line(app: &App, palette: &ThemePalette) -> Line<'static> {
    let (bitbake, tone) = header_bitbake_status(app);
    Line::from(vec![
        Span::styled("BitBake: ", palette.role(palette.muted, Modifier::DIM)),
        status_label(
            tone,
            bitbake,
            status_tone_style(palette, tone).add_modifier(Modifier::BOLD),
        ),
    ])
}

include!("header/footer.rs");

pub(crate) fn transient_status_tone(kind: TransientStatusKind) -> StatusTone {
    match kind {
        TransientStatusKind::Error => StatusTone::Error,
        TransientStatusKind::Confirmation | TransientStatusKind::Warning => StatusTone::Warning,
        TransientStatusKind::Success => StatusTone::Success,
        TransientStatusKind::Notification => StatusTone::Info,
        TransientStatusKind::Reconnecting => StatusTone::Pending,
        TransientStatusKind::Activity => StatusTone::Running,
    }
}

fn header_bitbake_status(app: &App) -> (&'static str, StatusTone) {
    if app.daemon.status == yoctui_model::ClientReplicaStatus::Current {
        if app.daemon.bitbake == yoctui_model::ClientDaemonLifecycle::Disconnected {
            use yoctui_model::ClientMetadataStatus as Metadata;
            match app.daemon.metadata {
                Metadata::Connecting => return ("Connecting", StatusTone::Pending),
                Metadata::Loading => return ("Loading", StatusTone::Pending),
                Metadata::Ready => return ("Idle", StatusTone::Info),
                _ => {}
            }
        }
        (
            daemon_lifecycle_label(app.daemon.bitbake),
            daemon_lifecycle_tone(app.daemon.bitbake),
        )
    } else {
        ("Unavailable", StatusTone::Disabled)
    }
}
