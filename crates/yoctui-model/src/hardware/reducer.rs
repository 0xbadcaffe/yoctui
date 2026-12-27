use super::*;

pub(crate) fn reduce_hardware(app: &mut App, action: HardwareAction) -> Option<Effect> {
    if let HardwareAction::Project(action) = action {
        return projects::reduce_hardware_project(app, action);
    }
    if matches!(
        action,
        HardwareAction::OpenSelected | HardwareAction::EditSelected | HardwareAction::PreviewInYazi
    ) {
        let edit = matches!(action, HardwareAction::EditSelected);
        let preview = matches!(action, HardwareAction::PreviewInYazi);
        let (mut document, root) = if (edit || preview)
            && let Some(viewer) = &app.hardware.viewer
        {
            (
                viewer.document.clone(),
                app.hardware.project_view_root.clone(),
            )
        } else if (edit || preview) && app.hardware.projects.visible {
            let project = app.hardware.projects.project.as_ref()?;
            let entry = app
                .hardware
                .projects
                .entries
                .get(app.hardware.projects.selection)?;
            if entry.is_directory {
                return None;
            }
            (
                HardwareDocument {
                    path: entry.path.clone(),
                    category: HardwareCategory::Other,
                    kind: HardwareDocumentKind::Text,
                },
                Some(project.root.clone()),
            )
        } else {
            (app.hardware.selected_document()?.clone(), None)
        };
        if preview {
            let Some(
                kind @ (HardwareDocumentKind::Pdf
                | HardwareDocumentKind::Svg
                | HardwareDocumentKind::Raster),
            ) = HardwareDocumentKind::from_path(&document.path)
            else {
                app.notification = Some("Select a PDF or image to preview in Yazi.".into());
                return None;
            };
            document.kind = kind;
            if let Err(error) = document.validate() {
                app.notification = Some(error);
                return None;
            }
            return Some(Effect::Hardware(HardwareEffect::PreviewInYazi {
                document,
                root,
            }));
        }
        if edit {
            document.kind = HardwareDocumentKind::Text;
        }
        return viewer::open(app, document, root);
    }
    let state = &mut app.hardware;
    match action {
        HardwareAction::SchematicExport { generation, path } => {
            let viewer = state.viewer.as_ref()?;
            if viewer.generation != generation {
                return None;
            }
            let document = HardwareDocument {
                path,
                category: viewer.document.category,
                kind: HardwareDocumentKind::Pdf,
            };
            state.viewer = None;
            let root = state.project_view_root.take();
            return viewer::open(app, document, root);
        }
        HardwareAction::DesktopOpened { path, result } => {
            app.notification = Some(match result {
                Ok(()) => {
                    state.missing_paths.remove(&path);
                    "PDF opened in your desktop reader.".into()
                }
                Err(message) => format!("Opening PDF failed: {message}"),
            });
        }
        HardwareAction::Project(_) => unreachable!("project actions are routed above"),
        HardwareAction::GraphicsCapabilityDetected(capability) => {
            state.graphics_capability = capability;
        }
        HardwareAction::Install(documents) => match validate_hardware_documents(&documents) {
            Ok(()) => {
                state.documents = documents;
                state.missing_paths.retain(|path| {
                    state
                        .documents
                        .iter()
                        .any(|document| &document.path == path)
                });
                state.selection = 0;
            }
            Err(message) => app.notification = Some(message),
        },
        HardwareAction::SelectCategory { delta } => {
            let index = HardwareCategory::ALL
                .iter()
                .position(|category| category == &state.category)
                .unwrap_or(0);
            state.category =
                HardwareCategory::ALL[shifted_index(index, delta, HardwareCategory::ALL.len())];
            state.selection = 0;
        }
        HardwareAction::SelectDocument { delta } => {
            state.selection =
                shifted_index(state.selection, delta, state.visible_documents().len());
        }
        HardwareAction::OpenBrowser { directory } => {
            let generation = next_generation(&mut state.browser_generation);
            state.browser = Some(HardwareBrowserState {
                directory: directory.clone(),
                entries: Vec::new(),
                selection: 0,
                category: state.category,
                generation,
                loading: true,
                error: None,
            });
            return Some(Effect::Hardware(HardwareEffect::Browse {
                generation,
                directory,
            }));
        }
        HardwareAction::BrowserLoaded {
            generation,
            directory,
            mut entries,
        } => {
            if let Some(browser) = &mut state.browser
                && browser.generation == generation
            {
                entries.truncate(MAX_HARDWARE_BROWSER_ENTRIES);
                browser.directory = directory;
                browser.entries = entries;
                browser.selection = 0;
                browser.loading = false;
                browser.error = None;
            }
        }
        HardwareAction::BrowserFailed {
            generation,
            message,
        } => {
            if let Some(browser) = &mut state.browser
                && browser.generation == generation
            {
                browser.loading = false;
                browser.error = Some(message);
            }
        }
        HardwareAction::SelectBrowserEntry { delta } => {
            if let Some(browser) = &mut state.browser {
                browser.selection = shifted_index(browser.selection, delta, browser.entries.len());
            }
        }
        HardwareAction::SelectBrowserCategory { delta } => {
            if let Some(browser) = &mut state.browser {
                let index = HardwareCategory::ALL
                    .iter()
                    .position(|value| value == &browser.category)
                    .unwrap_or(0);
                browser.category =
                    HardwareCategory::ALL[shifted_index(index, delta, HardwareCategory::ALL.len())];
            }
        }
        HardwareAction::EnterBrowserEntry => {
            let browser = state.browser.as_mut()?;
            if browser.loading {
                return None;
            }
            let entry = browser.entries.get(browser.selection)?.clone();
            if entry.is_directory {
                browser.generation = next_generation(&mut state.browser_generation);
                browser.loading = true;
                browser.error = None;
                return Some(Effect::Hardware(HardwareEffect::Browse {
                    generation: browser.generation,
                    directory: entry.path,
                }));
            }
        }
        HardwareAction::BrowseParent => {
            let browser = state.browser.as_mut()?;
            if browser.loading {
                return None;
            }
            let parent = browser.directory.parent()?.to_path_buf();
            browser.generation = next_generation(&mut state.browser_generation);
            browser.loading = true;
            browser.error = None;
            return Some(Effect::Hardware(HardwareEffect::Browse {
                generation: browser.generation,
                directory: parent,
            }));
        }
        HardwareAction::ConfirmAdd => {
            let browser = state.browser.as_ref()?;
            if browser.loading {
                return None;
            }
            let entry = browser.entries.get(browser.selection)?;
            let kind = entry.kind?;
            if entry.is_directory
                || state
                    .documents
                    .iter()
                    .any(|document| document.path == entry.path)
            {
                app.notification = Some("That Hardware document is already in the library.".into());
                return None;
            }
            let document = HardwareDocument {
                path: entry.path.clone(),
                category: browser.category,
                kind,
            };
            if let Err(message) = document.validate() {
                app.notification = Some(message);
                return None;
            }
            if state.documents.len() >= MAX_HARDWARE_DOCUMENTS {
                app.notification = Some(format!(
                    "Hardware library is limited to {MAX_HARDWARE_DOCUMENTS} documents."
                ));
                return None;
            }
            state.last_directory = Some(browser.directory.clone());
            state.category = browser.category;
            state.documents.push(document);
            state.documents.sort_by_cached_key(|document| {
                (
                    HardwareCategory::ALL
                        .iter()
                        .position(|value| value == &document.category),
                    document.name().to_lowercase(),
                )
            });
            state.selection = state
                .documents
                .iter()
                .filter(|document| document.category == state.category)
                .position(|document| document.path == entry.path)
                .unwrap_or(0);
            state.browser = None;
            return Some(Effect::Hardware(HardwareEffect::Persist(
                state.documents.clone(),
            )));
        }
        HardwareAction::CancelBrowser => state.browser = None,
        HardwareAction::OpenSelected
        | HardwareAction::EditSelected
        | HardwareAction::PreviewInYazi => {
            unreachable!("viewer creation routed above")
        }
        HardwareAction::Reload => {
            let viewer = state.viewer.as_mut()?;
            let request = viewer.start_load();
            state.viewer_generation = viewer.generation;
            return Some(viewer::load_effect(state, request));
        }
        HardwareAction::PreviewLoaded {
            generation,
            page_count,
            preview,
            mut searchable_text,
        } => {
            let viewer = state.viewer.as_mut()?;
            if viewer.generation != generation {
                return None;
            }
            if let HardwarePreview::Source(content) = &preview
                && (viewer.document.kind != HardwareDocumentKind::Text
                    || content.len() > TEXTAREA_MAX_BYTES
                    || !hardware_source_is_text(content))
            {
                viewer.loading = false;
                viewer.error =
                    Some("Hardware source is binary or exceeds the 1 MiB editor limit.".into());
                return None;
            }
            if let HardwarePreview::Raster(raster) = &preview
                && let Err(message) = raster.validate()
            {
                viewer.loading = false;
                viewer.error = Some(message);
                return None;
            }
            let mut bytes = 0usize;
            searchable_text.retain(|line| {
                bytes = bytes.saturating_add(line.len());
                bytes <= MAX_HARDWARE_TEXT_BYTES
            });
            viewer.page_count = page_count.max(1);
            viewer.page = viewer.page.min(viewer.page_count).max(1);
            viewer.preview = Some(preview);
            viewer.searchable_text = searchable_text;
            if viewer.searchable_text.is_empty() {
                viewer.presentation = HardwarePresentation::Page;
            }
            viewer.loading = false;
            viewer.error = None;
            viewer.rebuild_matches();
            state.missing_paths.remove(&viewer.document.path);
            viewer::edit_loaded_source(app);
        }
        HardwareAction::PreviewFailed {
            generation,
            message,
        } => {
            let viewer = state.viewer.as_mut()?;
            if viewer.generation == generation {
                viewer.loading = false;
                viewer.error = Some(message);
            }
        }
        HardwareAction::ChangePage { delta } => {
            let viewer = state.viewer.as_mut()?;
            let page = shifted_index(viewer.page.saturating_sub(1), delta, viewer.page_count) + 1;
            if page != viewer.page {
                viewer.page = page;
                viewer.pan_x = 0;
                viewer.pan_y = 0;
                let request = viewer.start_load();
                state.viewer_generation = viewer.generation;
                return Some(viewer::load_effect(state, request));
            }
        }
        HardwareAction::FirstPage => {
            return reduce_hardware(app, HardwareAction::ChangePage { delta: isize::MIN });
        }
        HardwareAction::LastPage => {
            return reduce_hardware(app, HardwareAction::ChangePage { delta: isize::MAX });
        }
        HardwareAction::Zoom { delta } => {
            let viewer = state.viewer.as_mut()?;
            viewer.zoom_percent = viewer
                .zoom_percent
                .saturating_add_signed(delta)
                .clamp(25, 400);
        }
        HardwareAction::ResetZoom => {
            let viewer = state.viewer.as_mut()?;
            viewer.zoom_percent = 100;
            viewer.fit_width = false;
            viewer.pan_x = 0;
            viewer.pan_y = 0;
        }
        HardwareAction::FitWidth => {
            let viewer = state.viewer.as_mut()?;
            viewer.fit_width = true;
            viewer.zoom_percent = 100;
            viewer.pan_x = 0;
            viewer.pan_y = 0;
        }
        HardwareAction::TogglePresentation => {
            let viewer = state.viewer.as_mut()?;
            if matches!(viewer.preview, Some(HardwarePreview::Raster(_))) {
                viewer.presentation = match viewer.presentation {
                    HardwarePresentation::Page if !viewer.searchable_text.is_empty() => {
                        HardwarePresentation::Text
                    }
                    HardwarePresentation::Page => HardwarePresentation::Page,
                    HardwarePresentation::Text => HardwarePresentation::Page,
                };
                viewer.pan_x = 0;
                viewer.pan_y = 0;
            }
        }
        HardwareAction::Pan {
            horizontal,
            vertical,
        } => {
            let viewer = state.viewer.as_mut()?;
            viewer.pan_x = viewer.pan_x.saturating_add_signed(horizontal);
            viewer.pan_y = viewer.pan_y.saturating_add_signed(vertical);
            if viewer.presentation == HardwarePresentation::Text
                || matches!(viewer.preview, Some(HardwarePreview::Text { .. }))
            {
                let lines = match &viewer.preview {
                    Some(HardwarePreview::Text { lines, .. }) => lines,
                    _ => &viewer.searchable_text,
                };
                viewer.pan_y = viewer.pan_y.min(lines.len().saturating_sub(1));
                if horizontal > 0 {
                    let longest = lines
                        .iter()
                        .map(|line| line.chars().count())
                        .max()
                        .unwrap_or(0);
                    viewer.pan_x = viewer.pan_x.min(longest.saturating_sub(1));
                }
            }
        }
        HardwareAction::BeginSearch => {
            if let Some(viewer) = &mut state.viewer {
                if matches!(viewer.preview, Some(HardwarePreview::Raster(_)))
                    && !viewer.searchable_text.is_empty()
                    && viewer.presentation == HardwarePresentation::Page
                {
                    viewer.presentation = HardwarePresentation::Text;
                    viewer.pan_x = 0;
                    viewer.pan_y = 0;
                }
                viewer.searching = true;
            }
        }
        HardwareAction::AppendSearch(character) => {
            if let Some(viewer) = &mut state.viewer
                && viewer.query.chars().count() < MAX_HARDWARE_QUERY_CHARS
            {
                viewer.query.push(character);
                viewer.rebuild_matches();
            }
        }
        HardwareAction::BackspaceSearch => {
            if let Some(viewer) = &mut state.viewer {
                viewer.query.pop();
                viewer.rebuild_matches();
            }
        }
        HardwareAction::FinishSearch => {
            if let Some(viewer) = &mut state.viewer {
                viewer.searching = false;
            }
        }
        HardwareAction::NextMatch { backwards } => {
            if let Some(viewer) = &mut state.viewer
                && !viewer.matches.is_empty()
            {
                viewer.match_selection = if backwards {
                    viewer
                        .match_selection
                        .checked_sub(1)
                        .unwrap_or(viewer.matches.len() - 1)
                } else {
                    (viewer.match_selection + 1) % viewer.matches.len()
                };
                if matches!(viewer.preview, Some(HardwarePreview::Raster(_))) {
                    viewer.presentation = HardwarePresentation::Text;
                }
                viewer.pan_x = 0;
                viewer.pan_y = viewer.matches[viewer.match_selection];
            }
        }
        HardwareAction::CloseViewer => {
            state.viewer = None;
            state.project_view_root = None;
        }
        HardwareAction::BeginRemove => state.removal_pending = state.selected_document().cloned(),
        HardwareAction::ConfirmRemove => {
            let document = state.removal_pending.take()?;
            state
                .documents
                .retain(|candidate| candidate.path != document.path);
            state.missing_paths.remove(&document.path);
            state.selection = state
                .selection
                .min(state.visible_documents().len().saturating_sub(1));
            return Some(Effect::Hardware(HardwareEffect::Persist(
                state.documents.clone(),
            )));
        }
        HardwareAction::CancelRemove => state.removal_pending = None,
    }
    None
}
