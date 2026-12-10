use super::*;

impl InteractiveRuntime {
    pub(super) async fn handle_mouse(&mut self, mouse: crossterm::event::MouseEvent) -> Result<()> {
        let runtime = self;
        if runtime.app.operation_display.list_open {
            use crossterm::event::MouseEventKind;
            match mouse.kind {
                MouseEventKind::ScrollUp => runtime.scroll_operation_list(-3),
                MouseEventKind::ScrollDown => runtime.scroll_operation_list(3),
                _ => {}
            }
            return Ok(());
        }
        if runtime.app.editor_settings.draft.is_some() {
            return Ok(());
        }
        if runtime.app.screen == Screen::Daemons
            && (runtime.app.daemon_manager.editing || runtime.app.daemon_manager.review.is_some())
        {
            return Ok(());
        }
        if runtime.app.terminal.mode == yoctui_model::TerminalWorkbenchMode::KillConfirmation {
            return Ok(());
        }
        if runtime.app.screen == Screen::Hardware
            && (runtime.app.hardware.projects.form.is_some()
                || runtime.app.hardware.projects.import_browser.is_some())
        {
            return Ok(());
        }
        if runtime.app.saved_builds.environment.loading {
            return Ok(());
        }
        let kind = mouse_kind_from_event(mouse.kind);
        let terminal_size = runtime.terminal.size()?;
        if mouse.row == 2
            && matches!(
                mouse.kind,
                event::MouseEventKind::Down(event::MouseButton::Left)
            )
            && terminal_size.width >= 80
            && terminal_size.height >= 24
        {
            let right = terminal_size.width - 1;
            let width = yoctui_ui::operation_header_width(&runtime.app, right - 1);
            if (right - width..right).contains(&mouse.column)
                && runtime.route_operation_list(
                    Input::F10,
                    event::KeyEvent::new(event::KeyCode::F(10), event::KeyModifiers::NONE),
                )
            {
                return Ok(());
            }
        }
        if let Some(action) = runtime.hardware_native_graphics.mouse_action(
            &runtime.app,
            terminal_size.width,
            terminal_size.height,
            mouse,
        ) {
            let _ = compatibility_workspace_action(&mut runtime.app, action);
            return Ok(());
        }
        if let Some(kind) = kind
            && let Some(action) = mouse_action_for_app(
                MouseInput {
                    kind,
                    column: mouse.column,
                    row: mouse.row,
                },
                &runtime.app,
                terminal_size.width,
                terminal_size.height,
            )
        {
            if matches!(action, Action::Workbench(_)) {
                runtime.apply_workbench_action(action).await;
                return Ok(());
            }
            match compatibility_workspace_action(&mut runtime.app, action) {
                Some(effect @ Effect::Terminal(_)) => {
                    let _ = submit_daemon_effect(
                        &mut runtime.daemon_runtime,
                        &mut runtime.app,
                        &effect,
                    );
                }
                Some(effect @ Effect::FileDiff(_)) => runtime.file_diff_io.submit(effect),
                Some(effect @ Effect::KernelDebug(_)) => runtime.kernel_debug_io.submit(effect),
                Some(Effect::InspectKernel) => {
                    runtime.begin_platform_inspection(
                        platform_inspection_operation::PlatformInspectionRequest::Kernel,
                    );
                }
                Some(Effect::InspectFirmware) => {
                    runtime.begin_platform_inspection(
                        platform_inspection_operation::PlatformInspectionRequest::Firmware,
                    );
                }
                Some(effect @ (Effect::GetPackageInventory(_) | Effect::GetPackageDetail(_))) => {
                    begin_package_operation(
                        &mut runtime.app,
                        &runtime.package_adapter,
                        &mut runtime.package_operation,
                        effect,
                    );
                }
                Some(effect @ Effect::GetImageArtifacts(_)) => {
                    begin_image_artifact_operation(
                        &mut runtime.app,
                        runtime.image_artifact_adapter.as_ref(),
                        &mut runtime.image_artifact_operation,
                        effect,
                    );
                }
                Some(effect @ Effect::GetRootfsComposition(_)) => {
                    begin_rootfs_composition_operation(
                        runtime.backend.as_mut(),
                        &mut runtime.app,
                        &runtime.session_build_dir,
                        &mut runtime.rootfs_composition_operation,
                        effect,
                        runtime.daemon_attached,
                    )
                    .await;
                }
                Some(effect @ Effect::Hardware(yoctui_model::HardwareEffect::Load(_)))
                | Some(
                    effect @ Effect::Hardware(yoctui_model::HardwareEffect::OpenDesktop { .. }),
                )
                | Some(
                    effect @ Effect::Hardware(yoctui_model::HardwareEffect::LoadProject { .. }),
                ) => {
                    runtime.hardware_io.submit(effect);
                }
                Some(Effect::LoadLayerBrowserDirectory {
                    layer,
                    root,
                    directory,
                }) => {
                    runtime
                        .layer_browser_io
                        .directory(&mut runtime.app, layer, root, directory);
                }
                Some(Effect::LoadLayerBrowserPreview(path)) => {
                    runtime.layer_browser_io.preview(&mut runtime.app, path);
                }
                Some(Effect::OpenInEditor(path)) => {
                    open_in_editor(
                        &runtime.guard,
                        &mut runtime.app,
                        path,
                        runtime.editor_command.as_deref(),
                    )
                    .await;
                }
                Some(effect @ Effect::InspectSdkTools) => {
                    begin_sdk_capability_operation(
                        &mut runtime.app,
                        runtime.sdk_tool_adapter.as_ref(),
                        &mut runtime.sdk_capability_operation,
                        effect,
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }
}
