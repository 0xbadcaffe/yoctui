pub fn reduce_raw_mode(
    state: &mut RawModeState,
    catalog: &RawCatalog,
    authority: Option<&DaemonCompatibilitySnapshot>,
    action: RawModeAction,
) {
    reconcile_raw_mode(state, catalog);
    match action {
        RawModeAction::SelectCategory { delta } => select_raw_category(state, catalog, delta),
        RawModeAction::SelectCommand { delta } => select_raw_command(state, catalog, delta),
        RawModeAction::FocusCategories => {
            state.browser_column = RawBrowserColumn::Categories;
            state.focus = RawModeFocus::Categories;
        }
        RawModeAction::FocusCommands => {
            state.browser_column = RawBrowserColumn::Commands;
            state.focus = RawModeFocus::Commands;
        }
        RawModeAction::OpenSelected => open_raw_selected(state, catalog, authority),
        RawModeAction::Back => raw_mode_back(state),
        RawModeAction::BeginSearch => {
            state.search.editing = true;
            state.browser_column = RawBrowserColumn::Commands;
            state.focus = RawModeFocus::Search;
        }
        RawModeAction::AppendSearch(character) => {
            if state.search.editing
                && !character.is_control()
                && state.search.query.len() + character.len_utf8() <= MAX_RAW_SEARCH_BYTES
            {
                state.search.query.push(character);
                reconcile_raw_command(state, catalog);
            }
        }
        RawModeAction::BackspaceSearch => {
            if state.search.editing {
                state.search.query.pop();
                reconcile_raw_command(state, catalog);
            }
        }
        RawModeAction::FinishSearch => {
            state.search.editing = false;
            state.focus = match state.browser_column {
                RawBrowserColumn::Categories => RawModeFocus::Categories,
                RawBrowserColumn::Commands => RawModeFocus::Commands,
            };
        }
        RawModeAction::ClearSearch => {
            state.search.query.clear();
            reconcile_raw_command(state, catalog);
        }
        RawModeAction::SetParameterInput { parameter, input } => {
            set_raw_parameter_input(state, catalog, &parameter, input)
        }
        RawModeAction::ChooseParameter { parameter, value } => {
            choose_raw_parameter(state, catalog, &parameter, value)
        }
        RawModeAction::OpenRecipePicker {
            parameter,
            mut recipes,
        } => {
            let valid_parameter = state.form.as_ref().is_some_and(|form| {
                form.fields.contains_key(&parameter)
                    && catalog.command(&form.command).is_some_and(|command| {
                        command.parameters.iter().any(|candidate| {
                            candidate.id == parameter && candidate.kind == RawParameterKind::Recipe
                        })
                    })
            });
            recipes.retain(|recipe| {
                !recipe.is_empty()
                    && !recipe.starts_with('-')
                    && recipe.chars().all(|character| {
                        !character.is_whitespace() && !character.is_control()
                    })
            });
            recipes.sort();
            recipes.dedup();
            if valid_parameter && !recipes.is_empty() {
                state.recipe_picker = Some(RawRecipePicker {
                    parameter,
                    recipes,
                    query: String::new(),
                    selection: 0,
                });
                state.notification = None;
            } else {
                state.notification = Some("No authoritative recipes are available to choose.".into());
            }
        }
        RawModeAction::SelectRecipePicker { delta } => {
            if let Some(picker) = state.recipe_picker.as_mut() {
                let count = picker.filtered().len();
                picker.selection = shifted_index(picker.selection, count, delta);
            }
        }
        RawModeAction::AppendRecipePickerQuery(character) => {
            if let Some(picker) = state.recipe_picker.as_mut()
                && !character.is_control()
                && picker.query.len() + character.len_utf8() <= MAX_RAW_SEARCH_BYTES
            {
                picker.query.push(character);
                picker.selection = 0;
                state.notification = None;
            }
        }
        RawModeAction::PasteRecipePickerQuery(text) => {
            if let Some(picker) = state.recipe_picker.as_mut() {
                if text.chars().any(char::is_control)
                    || picker.query.len().saturating_add(text.len()) > MAX_RAW_SEARCH_BYTES
                {
                    state.notification = Some(format!(
                        "Recipe search accepts one line up to {MAX_RAW_SEARCH_BYTES} bytes."
                    ));
                } else if !text.is_empty() {
                    picker.query.push_str(&text);
                    picker.selection = 0;
                    state.notification = None;
                }
            }
        }
        RawModeAction::BackspaceRecipePickerQuery => {
            if let Some(picker) = state.recipe_picker.as_mut() {
                picker.query.pop();
                picker.selection = 0;
                state.notification = None;
            }
        }
        RawModeAction::ClearRecipePickerQuery => {
            if let Some(picker) = state.recipe_picker.as_mut() {
                picker.query.clear();
                picker.selection = 0;
                state.notification = None;
            }
        }
        RawModeAction::ConfirmRecipePicker => {
            let selected = state.recipe_picker.as_ref().and_then(|picker| {
                picker.selected_recipe().map(|recipe| {
                    (picker.parameter.clone(), RawParameterValue::Recipe(recipe.into()))
                })
            });
            if let Some((parameter, value)) = selected {
                choose_raw_parameter(state, catalog, &parameter, value);
                state.recipe_picker = None;
            }
        }
        RawModeAction::CancelRecipePicker => state.recipe_picker = None,
        RawModeAction::EditParameterInput { parameter, command } => {
            edit_raw_parameter_input(state, catalog, &parameter, command)
        }
        RawModeAction::SelectFormField { delta } => select_raw_form_field(state, delta),
        RawModeAction::EditAdditionalArguments(command) => {
            if let Some(form) = state.form.as_mut()
                && let Err(error) = form.additional_arguments.apply(command)
            {
                state.notification = Some(error.to_string());
            }
        }
        RawModeAction::RequestPreview => request_raw_preview(state, catalog, authority),
        RawModeAction::ScrollPreview { delta } => {
            state.preview_scroll = shifted_index(state.preview_scroll, usize::from(u16::MAX), delta);
        }
        RawModeAction::ConfirmPreview
        | RawModeAction::CopySelectedText
        | RawModeAction::CancelExecution(_)
        | RawModeAction::SetExecutionAttachment { .. } => {}
        RawModeAction::SubmissionFailed { request, message } => {
            // Do not invent an execution result for a process that never
            // started, or disturb a newer request / acknowledged execution.
            if state.output.request.as_ref() == Some(&request)
                && !state.execution_states.contains_key(&request)
            {
                if state.view == RawModeView::Execution {
                    state.leave_view();
                }
                state.notification = Some(message);
            }
        }
        RawModeAction::CloseExecution => {
            if state.return_stack.last().is_some_and(|(view, _)| *view == RawModeView::History) {
                state.leave_view();
                return;
            }
            state.execution = None;
            state.output = RawOutputViewState::default();
            state.form = None;
            state.preview = None;
            state.return_stack.clear();
            state.view = RawModeView::Browser;
            state.browser_column = RawBrowserColumn::Commands;
            state.focus = RawModeFocus::Commands;
        }
        RawModeAction::ToggleOutputFollow => {
            state.output.follow = !state.output.follow;
            if state.output.follow {
                state.output.vertical_scroll = 0;
            }
        }
        RawModeAction::SelectOutputStream(stream) => {
            state.output.stream = stream;
            state.output.vertical_scroll = 0;
            state.output.horizontal_scroll = 0;
        }
        RawModeAction::ScrollOutput {
            vertical,
            horizontal,
        } => {
            let (maximum_vertical, maximum_horizontal) = raw_output_scroll_bounds(state);
            state.output.vertical_scroll = shifted_index(
                state.output.vertical_scroll,
                maximum_vertical.saturating_add(1),
                vertical,
            );
            state.output.horizontal_scroll = shifted_index(
                state.output.horizontal_scroll,
                maximum_horizontal.saturating_add(1),
                horizontal,
            );
            if vertical != 0 {
                state.output.follow = vertical == isize::MIN;
            }
        }
        RawModeAction::BeginOutputSearch => state.output.searching = true,
        RawModeAction::AppendOutputSearch(character) => {
            if state.output.searching
                && !character.is_control()
                && state.output.query.len() + character.len_utf8() <= MAX_RAW_SEARCH_BYTES
            {
                state.output.query.push(character);
            }
        }
        RawModeAction::BackspaceOutputSearch => {
            if state.output.searching {
                state.output.query.pop();
            }
        }
        RawModeAction::FinishOutputSearch => state.output.searching = false,
        RawModeAction::ClearOutputSearch => state.output.query.clear(),
        RawModeAction::OpenExecution(command) => {
            if catalog.command(&command).is_some() {
                // A confirmed command starts a new execution session.  Its
                // return destination is always the catalog, rather than the
                // form and preview that initiated it.
                state.form = None;
                state.preview = None;
                state.return_stack.clear();
                state.view = RawModeView::Browser;
                state.browser_column = RawBrowserColumn::Commands;
                state.focus = RawModeFocus::Commands;
                state.execution = Some(command);
                state.output = RawOutputViewState::default();
                state.enter_view(RawModeView::Execution, RawModeFocus::Execution);
            }
        }
        RawModeAction::OpenHistory => {
            state.history_selection = state
                .history_selection
                .min(state.history_request_ids().len().saturating_sub(1));
            state.enter_view(RawModeView::History, RawModeFocus::History);
        }
        RawModeAction::SelectHistory { delta } => {
            state.history_selection =
                shifted_index(state.history_selection, state.history_request_ids().len(), delta)
        }
        RawModeAction::ActivateHistory => open_raw_history_output(state, catalog),
        RawModeAction::ReviewHistory => review_raw_history(state, catalog, authority),
        RawModeAction::OpenExecutionTerminal => {},
        RawModeAction::OpenFavorites => {
            state.favorite_selection = state
                .favorite_selection
                .min(state.favorites.len().saturating_sub(1));
            state.enter_view(RawModeView::Favorites, RawModeFocus::Favorites);
        }
        RawModeAction::SelectFavorite { delta } => {
            state.favorite_selection =
                shifted_index(state.favorite_selection, state.favorites.len(), delta)
        }
        RawModeAction::ActivateFavorite => activate_raw_favorite(state, catalog, authority),
        RawModeAction::ToggleFavorite => toggle_raw_favorite(state, catalog),
        RawModeAction::RenameFavorite { name } => rename_raw_favorite(state, name),
        action @ (RawModeAction::BeginFavoriteRename | RawModeAction::AppendFavoriteName(_)
            | RawModeAction::BackspaceFavoriteName | RawModeAction::ClearFavoriteName
            | RawModeAction::ConfirmFavoriteRename | RawModeAction::CancelFavoriteRename) =>
                edit_raw_favorite_name(state, action),
        RawModeAction::MoveFavorite { delta } => move_selected_raw_favorite(state, delta),
        RawModeAction::RemoveFavorite => request_raw_favorite_removal(state),
        RawModeAction::InspectFavorite => inspect_raw_favorite(state, catalog, authority),
        RawModeAction::ConfirmFavorite => confirm_raw_favorite(state),
        RawModeAction::CancelFavorite => cancel_raw_favorite(state),
        RawModeAction::ReprojectCatalog => reconcile_raw_mode(state, catalog),
        RawModeAction::ReprojectAuthority => reproject_raw_authority(state, catalog, authority),
        RawModeAction::DismissNotification => state.notification = None,
    }
    reconcile_raw_mode(state, catalog);
}
