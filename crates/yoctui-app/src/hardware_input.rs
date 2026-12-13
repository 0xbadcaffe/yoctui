//! Keyboard controls for the persistent Hardware library and viewer.

use crate::Input;
use std::path::PathBuf;
use yoctui_model::{Action, App, HardwareAction};
mod projects;

pub const HARDWARE_VIEWER_TOOLBAR: &str =
    "[-] [+] [0 Fit page] [w Fit width] [o Desktop PDF] [PgUp Prev] [PgDn Next]";

pub fn hardware_pdf_toggle(viewer: &yoctui_model::HardwareViewerState) -> Option<&'static str> {
    if viewer.document.kind != yoctui_model::HardwareDocumentKind::Pdf
        || viewer.searching
        || viewer.searchable_text.is_empty()
        || !matches!(
            viewer.preview,
            Some(yoctui_model::HardwarePreview::Raster(_))
        )
    {
        return None;
    }
    Some(match viewer.presentation {
        yoctui_model::HardwarePresentation::Page => "[v Read text]",
        yoctui_model::HardwarePresentation::Text => "[v Original PDF]",
    })
}

pub(crate) fn hardware_viewer_toolbar_action(column: u16) -> Option<Action> {
    let keys = [
        Input::Char('-'),
        Input::Char('+'),
        Input::Char('0'),
        Input::Char('w'),
        Input::Char('o'),
        Input::PageUp,
        Input::PageDown,
    ];
    let mut start = 0usize;
    for (label, key) in HARDWARE_VIEWER_TOOLBAR.split_inclusive(']').zip(keys) {
        let end = start + label.len();
        if usize::from(column) >= start + label.len() - label.trim_start().len()
            && usize::from(column) < end
        {
            return match key {
                Input::Char('-') => hardware(HardwareAction::Zoom { delta: -25 }),
                Input::Char('+') => hardware(HardwareAction::Zoom { delta: 25 }),
                Input::Char('0') => hardware(HardwareAction::ResetZoom),
                Input::Char('w') => hardware(HardwareAction::FitWidth),
                Input::Char('o') => hardware(HardwareAction::OpenDesktop),
                Input::PageUp => hardware(HardwareAction::ChangePage { delta: -1 }),
                Input::PageDown => hardware(HardwareAction::ChangePage { delta: 1 }),
                _ => None,
            };
        }
        start = end;
    }
    None
}

pub fn hardware_project_owns_input(app: &App, input: Input) -> bool {
    app.screen == yoctui_model::Screen::Hardware
        && app.hardware.projects.visible
        && app.active_dialog().is_none()
        && !app.menu.is_open()
        && !app.onboarding.open
        && (app.hardware.projects.form.is_some()
            || app.hardware.projects.import_browser.is_some()
            || (app.hardware.viewer.is_some() && matches!(input, Input::Esc | Input::Backspace))
            || (app.focus == yoctui_model::FocusTarget::Workspace
                && hardware_workspace_action(app, input).is_some()))
}

pub fn hardware_workspace_action(app: &App, input: Input) -> Option<Action> {
    let state = &app.hardware;
    if state.removal_pending.is_some() {
        return match input {
            Input::Enter | Input::Char('y') => hardware(HardwareAction::ConfirmRemove),
            Input::Esc | Input::Char('n') => hardware(HardwareAction::CancelRemove),
            _ => None,
        };
    }
    if let Some(viewer) = state.viewer.as_ref() {
        if viewer.searching {
            return match input {
                Input::Esc | Input::Enter => hardware(HardwareAction::FinishSearch),
                Input::Backspace => hardware(HardwareAction::BackspaceSearch),
                Input::Char(character) => hardware(HardwareAction::AppendSearch(character)),
                _ => None,
            };
        }
        if matches!(
            viewer.preview,
            Some(yoctui_model::HardwarePreview::Source(_))
        ) && matches!(input, Input::Enter | Input::Char('e'))
        {
            return hardware(HardwareAction::Reload);
        }
        return match input {
            Input::Esc | Input::Backspace => hardware(HardwareAction::CloseViewer),
            Input::Char('e') => hardware(HardwareAction::EditSelected),
            Input::PageUp | Input::Char('[') => hardware(HardwareAction::ChangePage { delta: -1 }),
            Input::PageDown | Input::Char(']') => hardware(HardwareAction::ChangePage { delta: 1 }),
            Input::Home => hardware(HardwareAction::FirstPage),
            Input::End => hardware(HardwareAction::LastPage),
            Input::Char('+' | '=') => hardware(HardwareAction::Zoom { delta: 25 }),
            Input::Char('-') => hardware(HardwareAction::Zoom { delta: -25 }),
            Input::Char('0') => hardware(HardwareAction::ResetZoom),
            Input::Char('w') => hardware(HardwareAction::FitWidth),
            Input::Char('o') => hardware(HardwareAction::OpenDesktop),
            Input::Char('v') => hardware(HardwareAction::TogglePresentation),
            Input::Left | Input::Char('h') => hardware(HardwareAction::Pan {
                horizontal: -4,
                vertical: 0,
            }),
            Input::Right | Input::Char('l') => hardware(HardwareAction::Pan {
                horizontal: 4,
                vertical: 0,
            }),
            Input::Up | Input::Char('k') => hardware(HardwareAction::Pan {
                horizontal: 0,
                vertical: -2,
            }),
            Input::Down | Input::Char('j') => hardware(HardwareAction::Pan {
                horizontal: 0,
                vertical: 2,
            }),
            Input::Char('/') => hardware(HardwareAction::BeginSearch),
            Input::Char('n') => hardware(HardwareAction::NextMatch { backwards: false }),
            Input::Alt('n') | Input::Char('N') => {
                hardware(HardwareAction::NextMatch { backwards: true })
            }
            Input::Char('r') => hardware(HardwareAction::Reload),
            _ => None,
        };
    }
    if state.projects.visible {
        if input == Input::Char('e')
            && state.projects.form.is_none()
            && state.projects.import_browser.is_none()
            && !state.projects.loading
        {
            return hardware(HardwareAction::EditSelected);
        }
        return projects::action(app, input);
    }
    if let Some(browser) = state.browser.as_ref() {
        return match input {
            Input::Esc => hardware(HardwareAction::CancelBrowser),
            Input::Up | Input::Char('k') => {
                hardware(HardwareAction::SelectBrowserEntry { delta: -1 })
            }
            Input::Down | Input::Char('j') => {
                hardware(HardwareAction::SelectBrowserEntry { delta: 1 })
            }
            Input::PageUp => hardware(HardwareAction::SelectBrowserEntry { delta: -10 }),
            Input::PageDown => hardware(HardwareAction::SelectBrowserEntry { delta: 10 }),
            Input::Left => hardware(HardwareAction::SelectBrowserCategory { delta: -1 }),
            Input::Right => hardware(HardwareAction::SelectBrowserCategory { delta: 1 }),
            Input::Backspace => hardware(HardwareAction::BrowseParent),
            Input::Enter => browser.entries.get(browser.selection).map_or_else(
                || hardware(HardwareAction::EnterBrowserEntry),
                |entry| {
                    hardware(if entry.is_directory {
                        HardwareAction::EnterBrowserEntry
                    } else {
                        HardwareAction::ConfirmAdd
                    })
                },
            ),
            Input::Char('a') if !browser.loading => hardware(HardwareAction::ConfirmAdd),
            _ => None,
        };
    }
    match input {
        Input::Char('e') => hardware(HardwareAction::EditSelected),
        Input::Char('p') => hardware(HardwareAction::Project(
            yoctui_model::HardwareProjectAction::Toggle,
        )),
        Input::Up | Input::Char('k') => hardware(HardwareAction::SelectDocument { delta: -1 }),
        Input::Down | Input::Char('j') => hardware(HardwareAction::SelectDocument { delta: 1 }),
        Input::PageUp => hardware(HardwareAction::SelectDocument { delta: -10 }),
        Input::PageDown => hardware(HardwareAction::SelectDocument { delta: 10 }),
        Input::Home => hardware(HardwareAction::SelectDocument { delta: isize::MIN }),
        Input::End => hardware(HardwareAction::SelectDocument { delta: isize::MAX }),
        Input::Left => hardware(HardwareAction::SelectCategory { delta: -1 }),
        Input::Right | Input::Tab => hardware(HardwareAction::SelectCategory { delta: 1 }),
        Input::BackTab => hardware(HardwareAction::SelectCategory { delta: -1 }),
        Input::Enter => hardware(HardwareAction::OpenSelected),
        Input::Char('r') => hardware(HardwareAction::OpenSelected),
        Input::Char('a') => hardware(HardwareAction::OpenBrowser {
            directory: state
                .last_directory
                .clone()
                .unwrap_or_else(|| PathBuf::from("/")),
        }),
        Input::Char('d') => hardware(HardwareAction::BeginRemove),
        _ => None,
    }
}

fn hardware(action: HardwareAction) -> Option<Action> {
    Some(Action::Hardware(action))
}
