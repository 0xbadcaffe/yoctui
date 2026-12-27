use super::*;

pub(super) fn reduce_actions(app: &mut App, action: Action) -> Option<Effect> {
    match action {
        Action::OpenOnboarding => {
            app.onboarding.open = true;
            app.onboarding.selected = app.onboarding.progress.current;
            app.onboarding.resume_after_dialog = None;
        }
        Action::DismissOnboarding => {
            app.onboarding.open = false;
            app.onboarding.resume_after_dialog = None;
            app.onboarding.progress.dismissed = true;
            synchronize_focus(app);
            return Some(Effect::PersistOnboarding);
        }
        Action::SelectOnboarding { delta } if app.onboarding.open => {
            app.onboarding.select(delta);
        }
        Action::SelectOnboarding { .. } => {}
        Action::ActivateOnboardingStep if app.onboarding.open => {
            let selected = app.onboarding.selected;
            if selected != OnboardingStep::Environment
                && app.onboarding_projection().rows.iter().any(|row| {
                    row.step == selected
                        && matches!(
                            row.status,
                            OnboardingStepStatus::Blocked | OnboardingStepStatus::Unavailable
                        )
                })
            {
                app.notification = Some("Complete or explicitly skip earlier steps, and satisfy this step's prerequisites first.".into());
                return None;
            }
            let route = onboarding_route(app, selected);
            app.notification = None;
            app.onboarding.resume_after_dialog = matches!(
                selected,
                OnboardingStep::Target | OnboardingStep::FirstBuild
            )
            .then_some(selected);
            app.onboarding.open = false;
            return update(app, route);
        }
        Action::ActivateOnboardingStep => {}
        Action::AdvanceOnboarding if app.onboarding.open => {
            let current = app.onboarding.progress.current;
            // n/s always apply to the current workflow step, not a browsed row.
            app.onboarding.selected = current;
            if !onboarding_completion_evidence(app, current) {
                app.notification = Some(format!(
                    "{} is not complete: {}",
                    current.title(),
                    app.onboarding_projection()
                        .rows
                        .iter()
                        .find(|row| row.step == current)
                        .map_or("its current prerequisite is not satisfied", |row| {
                            row.prerequisite.as_str()
                        })
                ));
            } else {
                app.notification = None;
                app.onboarding.progress.completed.insert(current);
                app.onboarding.progress.skipped.remove(&current);
                app.onboarding.move_after_current();
                synchronize_focus(app);
                return Some(Effect::PersistOnboarding);
            }
        }
        Action::AdvanceOnboarding => {}
        Action::SkipOnboardingStep if app.onboarding.open => {
            let current = app.onboarding.progress.current;
            app.onboarding.selected = current;
            app.onboarding.progress.skipped.insert(current);
            app.onboarding.progress.completed.remove(&current);
            app.onboarding.move_after_current();
            synchronize_focus(app);
            return Some(Effect::PersistOnboarding);
        }
        Action::SkipOnboardingStep => {}
        Action::RestartOnboarding if app.onboarding.open => {
            app.onboarding.progress = OnboardingProgress::default();
            app.onboarding.selected = OnboardingStep::Environment;
            synchronize_focus(app);
            return Some(Effect::PersistOnboarding);
        }
        Action::RestartOnboarding => {}
        Action::OnboardingPersisted => {}
        Action::OnboardingPersistenceFailed(message) => {
            app.notification = Some(format!("Onboarding progress was not saved: {message}"));
        }
        Action::ScrollCurrent { to_end } => {
            let action = current_collection_edge_action(app, to_end)?;
            return update(app, action);
        }
        Action::ProjectProfileAbsent => {
            app.project_profile = ProjectProfileState::Absent;
        }
        Action::ProjectProfileLoaded(profile) => match profile.validate() {
            Ok(()) => app.project_profile = ProjectProfileState::Loaded(profile),
            Err(error) => app.project_profile = ProjectProfileState::Invalid(error.to_string()),
        },
        Action::ProjectProfileLoadFailed(message) => {
            app.project_profile = ProjectProfileState::Invalid(message);
        }
        Action::PreviewProjectProfileGeneration(profile) => match profile.validate() {
            Ok(()) => app.project_profile = ProjectProfileState::GenerationPreview(profile),
            Err(error) => app.notification = Some(error.to_string()),
        },
        Action::ConfirmProjectProfileGeneration { replace } => {
            let ProjectProfileState::GenerationPreview(profile) = &app.project_profile else {
                return None;
            };
            let profile = profile.clone();
            app.project_profile = ProjectProfileState::Generating(profile.clone());
            return Some(Effect::GenerateProjectProfile { profile, replace });
        }
        Action::ProjectProfileGenerated(profile) => {
            app.project_profile = ProjectProfileState::Loaded(profile);
            app.notification = Some("Project profile generated.".into());
        }
        Action::ProjectProfileGenerationFailed(message) => {
            app.notification = Some(format!("Project profile was not generated: {message}"));
            if let ProjectProfileState::Generating(profile) = &app.project_profile {
                app.project_profile = ProjectProfileState::GenerationPreview(profile.clone());
            }
        }
        Action::SelectProjectProfileItem { delta } => {
            let count =
                project_profile_items(&app.project_profile, &app.workspace, &app.available_images)
                    .len();
            app.project_profile_selection = if delta < 0 {
                app.project_profile_selection
                    .saturating_sub(delta.unsigned_abs())
            } else {
                app.project_profile_selection
                    .saturating_add(delta as usize)
                    .min(count.saturating_sub(1))
            };
        }
        Action::ActivateProjectProfileItem => {
            let items =
                project_profile_items(&app.project_profile, &app.workspace, &app.available_images);
            let item = items.get(app.project_profile_selection)?;
            if !matches!(item.status, ProjectProfileItemStatus::Resolved) {
                app.notification = Some(format!("{} is not currently resolved.", item.label));
                return None;
            }
            let ProjectProfileState::Loaded(profile) = &app.project_profile else {
                app.notification = Some("Project profile is not ready for activation.".into());
                return None;
            };
            match item.kind {
                ProjectProfileItemKind::BuildPreset(index) => {
                    let preset = &profile.build_presets[index];
                    replace_dialog(
                        app,
                        Dialog::RecipeTaskConfirmation(BuildRequest {
                            targets: preset.targets.clone(),
                            task: None,
                            force: false,
                        }),
                    );
                }
                ProjectProfileItemKind::FavoriteRecipe(index) => {
                    let identity = &profile.favorites.recipes[index];
                    app.recipe_selection = app
                        .workspace
                        .recipes
                        .iter()
                        .position(|recipe| &recipe.name == identity)
                        .unwrap_or(0);
                    app.screen = Screen::Recipes;
                }
                ProjectProfileItemKind::FavoriteImage(_) => app.screen = Screen::Images,
                ProjectProfileItemKind::FavoriteLayer(index) => {
                    let identity = &profile.favorites.layers[index];
                    app.layer_selection = app
                        .workspace
                        .layers
                        .iter()
                        .position(|layer| &layer.name == identity)
                        .unwrap_or(0);
                    app.screen = Screen::Layers;
                }
                ProjectProfileItemKind::Workflow(_) => {
                    app.notification = Some(
                        "Workflow selected. Review each typed step; loading never executes it."
                            .into(),
                    );
                }
            }
        }
        Action::OpenRawFavorites => {
            let _ = update(app, Action::Open(Screen::RawMode));
            return update(app, Action::RawMode(RawModeAction::OpenFavorites));
        }
        Action::InspectKernel => {
            app.reconcile_platform_menuconfigs();
            if app.platform_menuconfig_busy() {
                return None;
            }
            if matches!(app.kernel.inventory, PlatformInventoryState::Loading(_)) {
                return None;
            }
            app.kernel.inventory =
                PlatformInventoryState::Loading(PlatformInspectionStage::Waiting);
            return Some(Effect::InspectKernel);
        }
        Action::KernelLoaded(inventory) => app.kernel.load_inventory(inventory),
        Action::KernelFailed(message) => {
            app.kernel.inventory = PlatformInventoryState::Failed(message);
        }
        Action::DeviceTreeParent => match app.screen {
            Screen::Firmware => app.firmware.ascend(),
            Screen::Kernel => app.kernel.ascend(),
            _ => {}
        },
        Action::CycleKernelView => {
            if app.kernel_debug.visible {
                app.kernel_debug.visible = false;
                app.kernel.view = PlatformView::Configuration;
            } else if app.kernel.view == PlatformView::DeviceTrees {
                return update(app, Action::KernelDebug(KernelDebugAction::Open));
            } else {
                app.kernel.cycle_view();
            }
        }
        Action::SetKernelView(view) => {
            app.kernel_debug.visible = false;
            app.kernel.view = view;
        }
        Action::SelectKernelFile { delta } => app.kernel.select(delta),
        Action::LaunchKernelMenuconfig => {
            app.reconcile_platform_menuconfigs();
            if app.platform_menuconfig_pending() {
                return None;
            }
            if app.platform_menuconfig_running() {
                if !app.platform_menuconfig_auto_open() {
                    app.toggle_platform_menuconfig_foreground();
                }
                return None;
            }
            if app.platform_menuconfig_busy() {
                app.notification =
                    Some("Finish the other menuconfig session before starting another.".into());
            } else if matches!(app.kernel.inventory, PlatformInventoryState::Loading(_)) {
                app.notification =
                    Some("Still inspecting the provider. Press m when inspection finishes.".into());
            } else if app.daemon.status != ClientReplicaStatus::Current {
                app.notification =
                    Some("Reconnect to a current daemon before opening kernel menuconfig.".into());
            } else if !app.build_environment.connected() {
                app.notification = Some("Verify the build environment first.".into());
            } else if !app.kernel.inventory().is_some_and(|inventory| {
                inventory
                    .tasks
                    .iter()
                    .any(|task| task == "menuconfig" || task == "do_menuconfig")
            }) {
                app.notification = Some(
                    "The kernel provider did not report an authoritative menuconfig task.".into(),
                );
            } else if let Some(cwd) = app.workspace.build_dir.clone() {
                let Some((program, arguments)) = platform_menuconfig_command(app, "virtual/kernel")
                else {
                    app.notification = Some(
                        "The detected BitBake executable is unavailable; refresh the build environment."
                            .into(),
                    );
                    return None;
                };
                open_terminal_launch(
                    app,
                    TerminalLaunchRequest {
                        name: "kernel menuconfig".into(),
                        kind: TerminalCreationKind::Menuconfig,
                        cwd,
                        program,
                        arguments,
                        completion: None,
                    },
                );
            } else {
                app.notification = Some("No authoritative build directory is available.".into());
            }
        }
        Action::TogglePlatformMenuconfigForeground => {
            app.toggle_platform_menuconfig_foreground();
            app.notification = Some(if app.platform_menuconfig_visible() {
                "Menuconfig input active; Ctrl+G returns to Yoctui.".into()
            } else {
                "Menuconfig remains running; Ctrl+G resumes it.".into()
            });
        }
        Action::OpenSelectedKernelFile => {
            if app.kernel.descend() {
                return None;
            }
            let Some(file) = app.kernel.selected_file().cloned() else {
                app.notification = Some("Select a kernel file first.".into());
                return None;
            };
            if !file.kind.is_text() {
                begin_platform_dtc_decompile(app, true);
                return None;
            }
            let Ok(relative) = file.path.strip_prefix(&file.root) else {
                app.notification =
                    Some("The selected file is outside its authoritative root.".into());
                return None;
            };
            return Some(Effect::OpenLayerBrowserEditor {
                layer: "Kernel".into(),
                root: file.root,
                file: relative.to_path_buf(),
            });
        }
        Action::ExploreSelectedKernelRoot => {
            let Some(file) = app.kernel.selected_file() else {
                app.notification = Some("Select a kernel file first.".into());
                return None;
            };
            return Some(Effect::OpenWorkspaceEditor {
                label: "Kernel".into(),
                root: file.root.clone(),
            });
        }
        Action::CompileSelectedKernelDts => begin_platform_dtc_compile(app, true),
        Action::DecompileSelectedKernelDtb => begin_platform_dtc_decompile(app, true),
        Action::InspectFirmware => {
            app.reconcile_platform_menuconfigs();
            if app.platform_menuconfig_busy() {
                return None;
            }
            if matches!(app.firmware.inventory, PlatformInventoryState::Loading(_)) {
                return None;
            }
            app.firmware.inventory =
                PlatformInventoryState::Loading(PlatformInspectionStage::Waiting);
            return Some(Effect::InspectFirmware);
        }
        Action::FirmwareLoaded(inventory) => app.firmware.load_inventory(inventory),
        Action::FirmwareFailed(message) => {
            app.firmware.inventory = PlatformInventoryState::Failed(message);
        }
        Action::CycleFirmwareView => app.firmware.cycle_view(),
        Action::SetFirmwareView(view) => app.firmware.view = view,
        Action::SelectFirmwareFile { delta } => app.firmware.select(delta),
        Action::LaunchFirmwareMenuconfig => {
            app.reconcile_platform_menuconfigs();
            if app.platform_menuconfig_pending() {
                return None;
            }
            if app.platform_menuconfig_running() {
                if !app.platform_menuconfig_auto_open() {
                    app.toggle_platform_menuconfig_foreground();
                }
                return None;
            }
            if app.platform_menuconfig_busy() {
                app.notification =
                    Some("Finish the other menuconfig session before starting another.".into());
            } else if matches!(app.firmware.inventory, PlatformInventoryState::Loading(_)) {
                app.notification =
                    Some("Still inspecting the provider. Press m when inspection finishes.".into());
            } else if app.daemon.status != ClientReplicaStatus::Current {
                app.notification = Some(
                    "Reconnect to a current daemon before opening firmware menuconfig.".into(),
                );
            } else if !app.build_environment.connected() {
                app.notification = Some("Verify the build environment first.".into());
            } else if !app.firmware.inventory().is_some_and(|inventory| {
                inventory
                    .tasks
                    .iter()
                    .any(|task| task == "menuconfig" || task == "do_menuconfig")
            }) {
                app.notification = Some(
                    "The detected firmware provider did not report an authoritative menuconfig task."
                        .into(),
                );
            } else if let (Some(cwd), Some(inventory)) =
                (app.workspace.build_dir.clone(), app.firmware.inventory())
            {
                let target = inventory.target.clone();
                let component = inventory.component.label().to_lowercase();
                let Some((program, arguments)) = platform_menuconfig_command(app, &target) else {
                    app.notification = Some(
                        "The detected BitBake executable is unavailable; refresh the build environment."
                            .into(),
                    );
                    return None;
                };
                open_terminal_launch(
                    app,
                    TerminalLaunchRequest {
                        name: format!("{component} menuconfig"),
                        kind: TerminalCreationKind::Menuconfig,
                        cwd,
                        program,
                        arguments,
                        completion: None,
                    },
                );
            } else {
                app.notification = Some("No authoritative build directory is available.".into());
            }
        }
        Action::OpenSelectedFirmwareFile => {
            if app.firmware.descend() {
                return None;
            }
            let Some(file) = app.firmware.selected_file().cloned() else {
                app.notification = Some("Select a firmware file first.".into());
                return None;
            };
            if !file.kind.is_text() {
                begin_platform_dtc_decompile(app, false);
                return None;
            }
            let Ok(relative) = file.path.strip_prefix(&file.root) else {
                app.notification =
                    Some("The selected file is outside its authoritative root.".into());
                return None;
            };
            return Some(Effect::OpenLayerBrowserEditor {
                layer: "Firmware".into(),
                root: file.root,
                file: relative.to_path_buf(),
            });
        }
        _ => unreachable!("action routed to the wrong reducer"),
    }
    synchronize_focus(app);
    None
}

fn platform_menuconfig_command(app: &App, target: &str) -> Option<(PathBuf, Vec<String>)> {
    let bitbake = app
        .workspace_compatibility
        .authority()?
        .snapshot
        .environment
        .available_tools
        .value()?
        .iter()
        .find(|tool| tool.id == "bitbake")?
        .executable
        .to_path_buf();
    Some((
        bitbake,
        vec![target.into(), "-c".into(), "menuconfig".into()],
    ))
}
