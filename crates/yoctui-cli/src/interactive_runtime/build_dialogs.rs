use super::*;

impl InteractiveRuntime {
    pub(super) async fn route_devtool_and_build_dialogs(
        &mut self,
        input: Input,
    ) -> Result<Option<KeyRouteOutcome>> {
        let runtime = self;
        if let Some(outcome) = runtime.route_extended_devtool_dialogs(input).await? {
            return Ok(Some(outcome));
        }
        if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolResetConfirmation(_))
        ) {
            let effect = devtool_reset_confirmation_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::DevtoolReset(plan)) = effect {
                if submit_daemon_effect(
                    &mut runtime.daemon_runtime,
                    &mut runtime.app,
                    &Effect::DevtoolReset(plan.clone()),
                )
                .is_some()
                {
                    return Ok(Some(KeyRouteOutcome::ContinueLoop));
                }
                let operation = plan.operation();
                if begin_devtool_job(
                    &mut runtime.app,
                    &mut runtime.devtool_jobs,
                    &mut runtime.devtool_runner,
                    &runtime.session_build_dir,
                    runtime.cancellation_timeout,
                    None,
                    operation,
                )
                .await
                {
                    runtime.pending_devtool_reset = Some(plan.identity);
                }
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolUpdateConfirmation(_))
        ) {
            let effect = devtool_update_confirmation_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::DevtoolUpdateRecipe(identity)) = effect {
                let known_jobs = runtime
                    .app
                    .daemon
                    .jobs
                    .iter()
                    .map(|job| job.id)
                    .collect::<Vec<_>>();
                if submit_daemon_effect(
                    &mut runtime.daemon_runtime,
                    &mut runtime.app,
                    &Effect::DevtoolUpdateRecipe(identity.clone()),
                )
                .is_some()
                {
                    runtime.pending_daemon_devtool_update = Some((identity, known_jobs));
                    return Ok(Some(KeyRouteOutcome::ContinueLoop));
                }
                let recipe = identity.name.clone();
                if begin_devtool_job(
                    &mut runtime.app,
                    &mut runtime.devtool_jobs,
                    &mut runtime.devtool_runner,
                    &runtime.session_build_dir,
                    runtime.cancellation_timeout,
                    None,
                    DevtoolOperation::UpdateRecipe { recipe },
                )
                .await
                {
                    runtime.pending_devtool_update = Some(identity);
                }
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolPatchConfirmation(_))
        ) {
            let effect = devtool_patch_confirmation_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::DevtoolUpdateRecipePatch(plan)) = effect {
                let known_jobs = runtime
                    .app
                    .daemon
                    .jobs
                    .iter()
                    .map(|job| job.id)
                    .collect::<Vec<_>>();
                if submit_daemon_effect(
                    &mut runtime.daemon_runtime,
                    &mut runtime.app,
                    &Effect::DevtoolUpdateRecipePatch(plan.clone()),
                )
                .is_some()
                {
                    runtime.pending_daemon_devtool_update = Some((plan.identity, known_jobs));
                    return Ok(Some(KeyRouteOutcome::ContinueLoop));
                }
                let operation = plan.operation();
                if begin_devtool_job(
                    &mut runtime.app,
                    &mut runtime.devtool_jobs,
                    &mut runtime.devtool_runner,
                    &runtime.session_build_dir,
                    runtime.cancellation_timeout,
                    None,
                    operation,
                )
                .await
                {
                    runtime.pending_devtool_update = Some(plan.identity);
                }
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolPatchPicker(_))
        ) {
            let _ = devtool_patch_picker_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolFinishConfirmation(_))
        ) {
            let effect = devtool_finish_confirmation_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::DevtoolFinish(plan)) = effect {
                let known_jobs = runtime.app.daemon.jobs.iter().map(|job| job.id).collect();
                if submit_daemon_effect(
                    &mut runtime.daemon_runtime,
                    &mut runtime.app,
                    &Effect::DevtoolFinish(plan.clone()),
                )
                .is_some()
                {
                    runtime.pending_daemon_devtool_finish = Some((plan.identity, known_jobs));
                    return Ok(Some(KeyRouteOutcome::ContinueLoop));
                }
                let request = plan.request();
                if begin_devtool_job(
                    &mut runtime.app,
                    &mut runtime.devtool_jobs,
                    &mut runtime.devtool_runner,
                    &runtime.session_build_dir,
                    runtime.cancellation_timeout,
                    None,
                    request.into(),
                )
                .await
                {
                    runtime.pending_devtool_finish = Some(plan.identity);
                }
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolFinishPicker(_))
        ) {
            let _ = devtool_finish_picker_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::DevtoolDeployConfirmation(_))
        ) {
            let effect = devtool_deploy_confirmation_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::DevtoolDeploy(plan)) = effect {
                if submit_daemon_effect(
                    &mut runtime.daemon_runtime,
                    &mut runtime.app,
                    &Effect::DevtoolDeploy(plan.clone()),
                )
                .is_some()
                {
                    return Ok(Some(KeyRouteOutcome::ContinueLoop));
                }
                let request = plan.request();
                if begin_devtool_job(
                    &mut runtime.app,
                    &mut runtime.devtool_jobs,
                    &mut runtime.devtool_runner,
                    &runtime.session_build_dir,
                    runtime.cancellation_timeout,
                    None,
                    request.into(),
                )
                .await
                {
                    runtime.pending_devtool_deploy = Some(plan.identity);
                }
            }
        } else if matches!(runtime.app.active_dialog(), Some(Dialog::DevtoolDeploy(_))) {
            let _ = devtool_deploy_dialog_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::BbmaskConfirmation(_))
        ) {
            let effect = match input {
                Input::Enter => {
                    compatibility_workspace_action(&mut runtime.app, Action::ConfirmBbmaskWrite)
                }
                Input::Esc => {
                    compatibility_workspace_action(&mut runtime.app, Action::CancelBbmaskWrite)
                }
                _ => None,
            };
            if let Some(Effect::WriteBbmask(value)) = effect {
                runtime.begin_bbmask_update(value);
            }
        } else if let Some(Dialog::BbmaskEdit(editor)) = runtime.app.active_dialog().cloned() {
            let action = match input {
                Input::Enter => Some(Action::PreviewBbmaskEdit),
                Input::Char('q') | Input::Esc if !editor.editing => Some(Action::CancelBbmaskEdit),
                input => popup_editor_action(editor.editing, input),
            };
            if let Some(Effect::CopyToClipboard(content)) =
                action.and_then(|action| compatibility_workspace_action(&mut runtime.app, action))
            {
                runtime.copy_content(content);
            }
        } else if matches!(runtime.app.active_dialog(), Some(Dialog::BuildCompletion)) {
            let action = if input == Input::Enter
                && runtime.app.build.status == BuildStatus::Failed
                && runtime.app.build.errors > 0
            {
                Action::OpenBuildCompletionErrors
            } else {
                Action::DismissBuildCompletion
            };
            let _ = compatibility_workspace_action(&mut runtime.app, action);
        } else if matches!(runtime.app.active_dialog(), Some(Dialog::ImagePicker(_))) {
            let _ = match input {
                Input::Enter => Some(Action::ConfirmImagePicker),
                Input::Esc | Input::Left => Some(Action::CancelImagePicker),
                _ => {
                    yoctui_app::row_or_page_delta(input).map(|delta| Action::SelectImage { delta })
                }
            }
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        } else if matches!(runtime.app.active_dialog(), Some(Dialog::RecipePicker(_))) {
            let effect = match input {
                Input::Enter => Some(Action::ConfirmRecipePicker),
                Input::Esc | Input::Left => Some(Action::CancelRecipePicker),
                _ => yoctui_app::row_or_page_delta(input)
                    .map(|delta| Action::SelectRecipePicker { delta }),
            }
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::GetDependencies(recipe)) = effect {
                runtime.begin_recipe_dependency_graph(recipe);
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::SignatureTaskPicker(_))
        ) {
            let effect = signature_task_picker_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(effect @ Effect::GetSignatureDump(_)) = effect {
                begin_signature_operation(
                    &mut runtime.app,
                    &runtime.signature_adapter,
                    &mut runtime.signature_operation,
                    effect,
                );
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::RecipeTaskPicker(_))
        ) {
            let _ = match input {
                Input::Enter => Some(Action::PreviewSelectedRecipeTask),
                Input::Esc | Input::Left => Some(Action::CancelRecipeTaskPicker),
                _ => yoctui_app::row_or_page_delta(input)
                    .map(|delta| Action::SelectRecipeTask { delta }),
            }
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::RecipeTaskLogPicker(_))
        ) {
            let effect = match input {
                Input::Enter => Some(Action::OpenSelectedRecipeTaskLog),
                Input::Esc | Input::Left => Some(Action::CancelRecipeTaskLogPicker),
                _ => yoctui_app::row_or_page_delta(input)
                    .map(|delta| Action::SelectRecipeTaskLog { delta }),
            }
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::OpenInEditor(path)) = effect {
                open_in_editor(
                    &runtime.guard,
                    &mut runtime.app,
                    path,
                    runtime.editor_command.as_deref(),
                )
                .await;
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::RecipePatchPicker(_))
        ) {
            let effect = match input {
                Input::Enter => Some(Action::OpenSelectedRecipePatch),
                Input::Esc | Input::Left => Some(Action::CancelRecipePatchPicker),
                _ => yoctui_app::row_or_page_delta(input)
                    .map(|delta| Action::SelectRecipePatch { delta }),
            }
            .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::OpenInEditor(path)) = effect {
                open_in_editor(
                    &runtime.guard,
                    &mut runtime.app,
                    path,
                    runtime.editor_command.as_deref(),
                )
                .await;
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::ConfigSourcePicker(_))
        ) {
            let effect = config_source_picker_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::OpenInEditor(path)) = effect {
                open_in_editor(
                    &runtime.guard,
                    &mut runtime.app,
                    path,
                    runtime.editor_command.as_deref(),
                )
                .await;
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::ConfigScopePicker(_))
        ) {
            let effect = config_scope_picker_action(input)
                .and_then(|action| compatibility_workspace_action(&mut runtime.app, action));
            if let Some(Effect::GetVariable(identity)) = effect {
                runtime.configuration_io.inspect(identity);
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::ConfigComparison(_))
        ) {
            if let Some(action) = config_compare_dialog_action(input) {
                let _ = compatibility_workspace_action(&mut runtime.app, action);
            }
        } else if let Some(Dialog::ConfigEdit { editor, .. }) = runtime.app.active_dialog().cloned()
        {
            let action = match input {
                Input::Enter => Some(Action::PreviewConfigEdit),
                Input::Char('q') | Input::Esc if !editor.editing => Some(Action::CancelConfigEdit),
                input => popup_editor_action(editor.editing, input),
            };
            if let Some(Effect::CopyToClipboard(content)) =
                action.and_then(|action| compatibility_workspace_action(&mut runtime.app, action))
            {
                runtime.copy_content(content);
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::ConfigEditConfirmation(_))
        ) {
            if let Some(action) = config_edit_confirmation_action(input)
                && let Some(Effect::WriteConfigAssignment(request)) =
                    compatibility_workspace_action(&mut runtime.app, action)
            {
                if runtime.configuration_write_pending() {
                    let _ = update(&mut runtime.app, Action::ConfigEditWriteFailed {
                        identity: request.identity,
                        message: "Another configuration write is in progress. Retry when it finishes.".into(),
                    });
                    return Ok(Some(KeyRouteOutcome::Handled));
                }
                let build_dir = runtime.session_build_dir.clone();
                runtime.start_command_io(command_io::WRITE_CONFIGURATION, false, async move {
                    let identity = request.identity.clone();
                    let result = write_config_assignment(&build_dir, request).await;
                    let outcome = command_io::outcome(&result);
                    let apply: command_io::Apply = Box::new(move |runtime| {
                        if runtime.session_build_dir != build_dir {
                            return;
                        }
                        let action = match result {
                            Ok(()) => {
                                runtime.configuration_io.saved(identity.clone());
                                Action::ConfigEditWriteSucceeded { identity }
                            }
                            Err(error) => Action::ConfigEditWriteFailed {
                                identity,
                                message: error.to_string(),
                            },
                        };
                        let _ = update(&mut runtime.app, action);
                    });
                    (outcome, Some(apply))
                });
            }
        } else if matches!(
            runtime.app.active_dialog(),
            Some(Dialog::RecipeTaskConfirmation(_))
        ) {
            let effect = match input {
                Input::Enter => {
                    compatibility_workspace_action(&mut runtime.app, Action::ConfirmRecipeTask)
                }
                Input::Esc => {
                    compatibility_workspace_action(&mut runtime.app, Action::CancelRecipeTask)
                }
                _ => None,
            };
            if let Some(Effect::Start(request)) = effect {
                begin_runtime_build(
                    &mut runtime.daemon_runtime,
                    &mut runtime.backend,
                    &mut runtime.app,
                    &mut runtime.build_jobs,
                    request,
                )
                .await;
            }
        } else {
            return runtime.route_build_options_dialogs(input).await;
        }
        Ok(Some(KeyRouteOutcome::Handled))
    }
}
