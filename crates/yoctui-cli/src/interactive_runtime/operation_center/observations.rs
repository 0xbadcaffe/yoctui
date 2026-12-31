use super::*;
use yoctui_model::*;

impl OperationCenter {
    pub(super) fn observe_workspaces(&mut self, app: &App) {
        use State::{Cancelled, Failed, Idle, Partial, Succeeded};
        let mut observe = |label, screen, state| {
            self.observe(Key::Workspace(label), label, screen, state, false);
        };
        macro_rules! inventory {
            ($label:literal, $screen:ident, $value:expr, $ty:ident $(, $pattern:pat => $result:expr)*) => {
                observe($label, Screen::$screen, match $value {
                    $ty::Loading { .. } => State::RUNNING,
                    $ty::Failed { message, .. } => Failed(message),
                    $ty::Partial { limitations, .. } => Partial(limitations.first().map_or("Some data was unavailable.", String::as_str)),
                    $ty::Available { .. } => Succeeded,
                    $($pattern => $result,)*
                    _ => Idle,
                });
            }
        }
        inventory!("Package inventory", Packages, &app.package_inventory, PackageInventoryState,
            PackageInventoryState::AvailableEmpty { .. } => Succeeded);
        if let Some(detail) = app
            .package_selection
            .as_ref()
            .and_then(|key| app.package_details.get(key))
        {
            inventory!("Package details", Packages, detail, PackageDetailState,
                PackageDetailState::AvailableEmpty { .. } => Succeeded);
        }
        inventory!("Image artifacts", Images, &app.image_artifacts, ImageArtifactInventoryState,
            ImageArtifactInventoryState::AvailableEmpty { .. } => Succeeded);
        inventory!("Root filesystem", Images, &app.rootfs_composition, RootfsCompositionState,
            RootfsCompositionState::AvailableEmpty { .. } => Succeeded,
            RootfsCompositionState::Unavailable { reason, .. } => Failed(reason),
            RootfsCompositionState::LoadingDetails { .. } => State::Active { stage: "Reading filesystem details", units: Some((1, 2)) });
        inventory!("SDK artifacts", Sdk, &app.sdk_artifacts, SdkArtifactInventoryState,
            SdkArtifactInventoryState::AvailableEmpty { .. } => Succeeded);
        inventory!("Signature dump", Signatures, &app.signature_dump, SignatureDumpState,
            SignatureDumpState::AvailableEmpty { .. } => Succeeded);
        inventory!("Compare signatures", Signatures, &app.signature_comparison, SignatureComparisonState,
            SignatureComparisonState::AvailableEmpty { .. } => Succeeded);
        inventory!(
            "Wic outputs",
            Images,
            &app.wic_outputs,
            WicOutputInventoryState
        );
        inventory!(
            "Wic devices",
            Images,
            &app.wic_devices,
            WicDeviceInventoryState
        );
        inventory!("Test results", Testing, &app.test_results, TestResultInventoryState,
            TestResultInventoryState::AvailableEmpty { .. } => Succeeded,
            TestResultInventoryState::Cancelled { .. } => Cancelled);
        inventory!("Compare test results", Testing, &app.test_comparison, TestComparisonState,
            TestComparisonState::Cancelled { .. } => Cancelled,
            TestComparisonState::TimedOut { .. } => Failed("Result comparison timed out."));
        inventory!("Security reports", Security, &app.security.inventory, SecurityInventoryState,
            SecurityInventoryState::AvailableEmpty { .. } => Succeeded,
            SecurityInventoryState::Cancelled { .. } => Cancelled);
        inventory!("QA reports", Qa, &app.qa.inventory, QaReportInventoryState,
            QaReportInventoryState::AvailableEmpty { .. } => Succeeded,
            QaReportInventoryState::Cancelled { .. } => Cancelled);
        observe(
            "Dependency graph",
            Screen::Dependencies,
            match &app.dependency_graph {
                DependencyGraphState::Loading { .. } => State::RUNNING,
                DependencyGraphState::Available(_)
                | DependencyGraphState::AvailableEmpty { .. } => Succeeded,
                DependencyGraphState::Partial { limitations, .. } => Partial(
                    limitations
                        .first()
                        .map_or("Graph is incomplete.", String::as_str),
                ),
                DependencyGraphState::Failed { message, .. } => Failed(message),
                _ => Idle,
            },
        );
        observe(
            "Global search",
            Screen::Dashboard,
            match &app.global_search_content {
                GlobalSearchContentState::Loading { .. }
                | GlobalSearchContentState::Streaming { .. } => State::RUNNING,
                GlobalSearchContentState::Ready {
                    truncated: true, ..
                } => Partial("Search reached its result limit."),
                GlobalSearchContentState::Ready { .. } => Succeeded,
                GlobalSearchContentState::Failed { message, .. } => Failed(message),
                _ => Idle,
            },
        );
        for (label, screen, state) in [
            ("Kernel inspection", Screen::Kernel, &app.kernel.inventory),
            (
                "Firmware inspection",
                Screen::Firmware,
                &app.firmware.inventory,
            ),
        ] {
            observe(
                label,
                screen,
                match state {
                    PlatformInventoryState::NotLoaded => Idle,
                    PlatformInventoryState::Loading(step) => State::Active {
                        stage: step.label(),
                        units: Some((
                            step.completed_steps().into(),
                            PlatformInspectionStage::TOTAL_STEPS.into(),
                        )),
                    },
                    PlatformInventoryState::Available(_) => Succeeded,
                    PlatformInventoryState::Failed(message) => Failed(message),
                },
            );
        }
        observe(
            "Build environment",
            Screen::BuildEnvironment,
            match &app.build_environment {
                BuildEnvironmentState::Verifying { .. } => State::RUNNING,
                BuildEnvironmentState::Connected(_) => Succeeded,
                BuildEnvironmentState::Failed { message, .. } => Failed(message),
                _ => Idle,
            },
        );
        let saved = &app.saved_builds.environment;
        // Preparation only opens a review. It neither starts a load nor
        // establishes a new connection, even if a previous daemon is live.
        observe(
            "Check environment paths and daemon",
            saved.review_screen.unwrap_or(Screen::BuildEnvironment),
            work_result(saved.preparing, saved.error.as_deref(), false),
        );
        observe(
            "Load build environment",
            Screen::BuildEnvironment,
            work_result(
                saved.loading,
                saved.error.as_deref(),
                !saved.preparing && saved.plan.is_none() && app.build_environment.connected(),
            ),
        );
        self.observe_local_tools(app);
    }

    fn observe_local_tools(&mut self, app: &App) {
        use State::{Cancelled, Failed, Idle, Succeeded};
        let mut observe = |label, screen, state| {
            self.observe(Key::Workspace(label), label, screen, state, false);
        };
        let projects = &app.hardware.projects;
        observe(
            "Hardware project files",
            Screen::Hardware,
            work_result(projects.loading, projects.error.as_deref(), true),
        );
        let workbench = &app.workbench;
        if let Some(browser) = &workbench.folder_browser {
            observe(
                "Choose Workbench folder",
                Screen::Workbench,
                work_result(browser.loading, browser.error.as_deref(), true),
            );
        }
        let mut reading_folders = !workbench.pending_folders.is_empty();
        let mut saving_files = false;
        let mut folder_error = None;
        let mut save_error = None;
        for session in &workbench.sessions {
            for folder in &session.folders {
                reading_folders |= folder.loading;
                folder_error = folder_error.or(folder.error.as_deref());
            }
            for tab in &session.tabs {
                saving_files |= tab.saving;
                save_error = save_error.or(tab.error.as_deref());
            }
        }
        observe(
            "Read Workbench files",
            Screen::Workbench,
            work_result(reading_folders, folder_error, true),
        );
        observe(
            "Save Workbench files",
            Screen::Workbench,
            work_result(saving_files, save_error, true),
        );
        if let Some(browser) = &app.hardware.browser {
            observe(
                "Browse hardware documents",
                Screen::Hardware,
                work_result(browser.loading, browser.error.as_deref(), true),
            );
        }
        let setup = &app.bitbake_setup;
        observe(
            "Discover BitBake setups",
            Screen::BuildEnvironment,
            work_result(setup.loading, setup.error.as_deref(), true),
        );
        observe(
            "Inspect setup fragments",
            Screen::BuildEnvironment,
            work_result(
                setup.management.loading,
                setup.management.error.as_deref(),
                true,
            ),
        );
        observe(
            "Compare files",
            Screen::DiffTool,
            work_result(
                app.file_diff.comparing,
                app.file_diff.error.as_deref(),
                app.file_diff.comparison.is_some(),
            ),
        );
        for (label, pane) in ["Read left file tree", "Read right file tree"]
            .into_iter()
            .zip(&app.file_diff.panes)
        {
            observe(
                label,
                Screen::DiffTool,
                work_result(
                    pane.loading,
                    pane.error.as_deref(),
                    app.file_diff.initialized,
                ),
            );
        }
        if let Some(viewer) = &app.hardware.viewer {
            observe(
                "Render hardware document",
                Screen::Hardware,
                work_result(viewer.loading, viewer.error.as_deref(), true),
            );
        }
        observe(
            "Prepare kernel debugging",
            Screen::Kernel,
            work_result(
                app.kernel_debug.pending.is_some(),
                app.kernel_debug.error.as_deref(),
                true,
            ),
        );
        observe(
            "Export JUnit results",
            Screen::Testing,
            match &app.test_junit_export {
                TestJunitExportState::Inspecting { .. } | TestJunitExportState::Running(_) => {
                    State::RUNNING
                }
                TestJunitExportState::Ready(_) | TestJunitExportState::Succeeded(_) => Succeeded,
                TestJunitExportState::Failed { message, .. }
                | TestJunitExportState::Lost { message, .. } => Failed(message),
                TestJunitExportState::TimedOut(_) => Failed("JUnit export timed out."),
                TestJunitExportState::Cancelled(_) => Cancelled,
                _ => Idle,
            },
        );
    }

    pub(super) fn observe_jobs(&mut self, app: &App) {
        let current = app.daemon.status == ClientReplicaStatus::Current;
        let first_snapshot = current && app.daemon.instance_id != self.daemon_instance;
        if first_snapshot {
            self.daemon_instance = app.daemon.instance_id;
            self.known_remote.clear();
            self.active
                .retain(|key, _| !matches!(key, Key::Daemon(_) | Key::Terminal(_)));
        }
        let revision = current.then_some((app.daemon.generation, app.daemon.sequence));
        if !first_snapshot && revision.is_some() && revision == self.daemon_revision {
            self.next_active
                .extend(self.active.extract_if(.., |key, _| {
                    matches!(key, Key::Daemon(_) | Key::Terminal(_))
                }));
        } else if current {
            let mut observed = std::collections::BTreeSet::new();
            for job in &app.daemon.jobs {
                let key = Key::Daemon(job.id);
                observed.insert(key);
                let state = match job.lifecycle {
                    ClientDaemonLifecycle::Connecting
                        if job.kind == ClientDaemonJobKind::BitBakeBuild =>
                    {
                        State::Active {
                            stage: "Preparing",
                            units: None,
                        }
                    }
                    ClientDaemonLifecycle::Connecting => State::Active {
                        stage: "Queued",
                        units: None,
                    },
                    ClientDaemonLifecycle::Running => State::Active {
                        stage: "Running",
                        units: job.progress_current.zip(job.progress_total),
                    },
                    ClientDaemonLifecycle::Stopping => State::Active {
                        stage: "Cancelling",
                        units: None,
                    },
                    _ if job.kind == ClientDaemonJobKind::BitBakeBuild => State::Idle,
                    ClientDaemonLifecycle::Exited if job.exit_code.is_none_or(|code| code == 0) => {
                        State::Succeeded
                    }
                    ClientDaemonLifecycle::Failed | ClientDaemonLifecycle::Exited => {
                        State::Failed("See Tasks and job output for details.")
                    }
                    ClientDaemonLifecycle::Lost => {
                        State::Failed("The daemon lost track of this job.")
                    }
                    ClientDaemonLifecycle::Cancelled => State::Cancelled,
                    ClientDaemonLifecycle::Disconnected => State::Idle,
                };
                self.observe(
                    key,
                    &job.label,
                    match job.kind {
                        ClientDaemonJobKind::Devtool => Screen::Devtool,
                        ClientDaemonJobKind::Qemu | ClientDaemonJobKind::Wic => Screen::Images,
                        ClientDaemonJobKind::Sdk => Screen::Sdk,
                        ClientDaemonJobKind::Testing => Screen::Testing,
                        ClientDaemonJobKind::Qa => Screen::Qa,
                        ClientDaemonJobKind::Security => Screen::Security,
                        ClientDaemonJobKind::Maintenance => Screen::Maintenance,
                        ClientDaemonJobKind::Raw => Screen::RawMode,
                        _ => Screen::Tasks,
                    },
                    state,
                    !first_snapshot && !self.known_remote.contains(&key),
                );
            }
            for terminal in &app.daemon.pty_sessions {
                let key = Key::Terminal(terminal.id);
                observed.insert(key);
                let new = !first_snapshot && !self.known_remote.contains(&key);
                let state = match terminal.lifecycle {
                    ClientDaemonLifecycle::Connecting => State::Active {
                        stage: "Starting terminal",
                        units: None,
                    },
                    ClientDaemonLifecycle::Running => State::Succeeded,
                    ClientDaemonLifecycle::Failed | ClientDaemonLifecycle::Lost => {
                        State::Failed("See Terminal Sessions for details.")
                    }
                    _ => State::Idle,
                };
                self.observe(key, &terminal.name, Screen::TerminalSessions, state, new);
            }
            self.known_remote = observed;
        }
        self.daemon_revision = revision;
        for session in &app.maintenance.sessions {
            let state = match session.status {
                MaintenanceSessionStatus::Queued => State::Active {
                    stage: "Queued",
                    units: None,
                },
                MaintenanceSessionStatus::Running => State::RUNNING,
                MaintenanceSessionStatus::Cancelling => State::Active {
                    stage: "Cancelling",
                    units: None,
                },
                MaintenanceSessionStatus::Succeeded => State::Succeeded,
                MaintenanceSessionStatus::Cancelled => State::Cancelled,
                MaintenanceSessionStatus::Failed
                | MaintenanceSessionStatus::TimedOut
                | MaintenanceSessionStatus::Lost => State::Failed(
                    session
                        .message
                        .as_deref()
                        .unwrap_or("See Maintenance for details."),
                ),
            };
            self.observe(
                Key::Maintenance(session.id.0),
                "Maintenance operation",
                Screen::Maintenance,
                state,
                false,
            );
        }
        for job in &app.background_jobs.jobs {
            let state = match job.status {
                BackgroundJobStatus::Queued | BackgroundJobStatus::Starting => State::Active {
                    stage: "Queued",
                    units: None,
                },
                BackgroundJobStatus::Running => State::Active {
                    stage: "Running",
                    units: match job.progress {
                        BackgroundJobProgress::Units { completed, total } => {
                            Some((completed, total))
                        }
                        BackgroundJobProgress::Percent(percent) => Some((percent.into(), 100)),
                        BackgroundJobProgress::Indeterminate => None,
                    },
                },
                BackgroundJobStatus::Cancelling => State::Active {
                    stage: "Cancelling",
                    units: None,
                },
                _ if job.kind == BackgroundJobKind::Build => State::Idle,
                BackgroundJobStatus::Succeeded => State::Succeeded,
                BackgroundJobStatus::Cancelled => State::Cancelled,
                BackgroundJobStatus::Failed | BackgroundJobStatus::Lost => State::Failed(
                    job.error
                        .as_ref()
                        .map_or("See Tasks for details.", |error| error.summary.as_str()),
                ),
            };
            self.observe(
                Key::Job(job.id.0),
                &job.title,
                job.context.workspace.unwrap_or(Screen::Tasks),
                state,
                false,
            );
        }
    }
}

fn work_result(loading: bool, error: Option<&str>, ready: bool) -> State<'_> {
    if loading {
        State::RUNNING
    } else if let Some(error) = error {
        State::Failed(error)
    } else if ready {
        State::Succeeded
    } else {
        State::Idle
    }
}
