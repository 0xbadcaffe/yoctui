use super::*;
use yoctui_model::{
    BuildEnvironmentProfile, BuildEnvironmentState, PlatformInspectionStage, PlatformInventoryState,
};

// A second Tinfoil connection can race the daemon's initial recipe parse.
// Leave the request queued until the daemon succeeds or reports a failure.
fn waiting_for_inventory(attached: bool, status: &yoctui_model::ClientMetadataStatus) -> bool {
    use yoctui_model::ClientMetadataStatus::{Connecting, Loading};
    attached && matches!(status, Connecting | Loading)
}

fn stage_timeout(stage: PlatformInspectionStage) -> Duration {
    // Multiple versions of one provider require BitBake's full recipe parse.
    // Only that lookup needs the same cold-cache budget as daemon startup.
    match stage {
        PlatformInspectionStage::ResolveProvider => crate::daemon_startup::COLD_RECIPE_TIMEOUT,
        _ => Duration::from_secs(120),
    }
}

async fn inspection_deadline(
    mut progress: tokio::sync::watch::Receiver<PlatformInspectionStage>,
) -> String {
    loop {
        let stage = *progress.borrow_and_update();
        let limit = stage_timeout(stage);
        match tokio::time::timeout(limit, progress.changed()).await {
            Ok(Ok(())) => continue,
            Ok(Err(_)) => return "Inspection progress channel closed.".into(),
            Err(_) => {
                return format!(
                    "Timed out after {} seconds. Last step: {}.",
                    limit.as_secs(),
                    stage.label(),
                );
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlatformInspectionRequest {
    Kernel,
    Firmware,
}

impl PlatformInspectionRequest {
    pub(super) fn from_effect(effect: &Effect) -> Option<Self> {
        match effect {
            Effect::InspectKernel => Some(Self::Kernel),
            Effect::InspectFirmware => Some(Self::Firmware),
            _ => None,
        }
    }

    pub(super) fn screen(self) -> Screen {
        match self {
            Self::Kernel => Screen::Kernel,
            Self::Firmware => Screen::Firmware,
        }
    }

    fn inventory(self, app: &mut App) -> &mut PlatformInventoryState {
        match self {
            Self::Kernel => &mut app.kernel.inventory,
            Self::Firmware => &mut app.firmware.inventory,
        }
    }
}

pub(super) struct PlatformInspectionOperation {
    request: PlatformInspectionRequest,
    handle: tokio::task::JoinHandle<Action>,
    cancel: tokio::sync::oneshot::Sender<()>,
    progress: tokio::sync::watch::Receiver<PlatformInspectionStage>,
}

impl InteractiveRuntime {
    pub(super) fn begin_platform_inspection(&mut self, request: PlatformInspectionRequest) {
        if !self.pending_platform_inspections.contains(&request)
            && self
                .platform_inspection_operation
                .as_ref()
                .is_none_or(|active| active.request != request)
        {
            self.pending_platform_inspections.push_back(request);
        }
    }

    pub(super) fn start_next_platform_inspection(&mut self) {
        if self.platform_inspection_operation.is_some()
            || self.app.platform_menuconfig_busy()
            || self.app.terminal.waiting_menuconfig.is_some()
            || waiting_for_inventory(self.daemon_attached, &self.app.daemon.metadata)
            || self.configuration_io.active()
            || self.recipe_inspection_operation.is_some()
        {
            return;
        }
        if let Some(request) = take_menuconfig_refresh(&mut self.app) {
            self.begin_platform_inspection(request);
        }
        let Some(request) = self.pending_platform_inspections.pop_front() else {
            return;
        };
        let build_dir = self.session_build_dir.clone();
        let source_dir = self.app.workspace.source_dir.clone();
        let profile = match &self.app.build_environment {
            BuildEnvironmentState::Connected(profile)
            | BuildEnvironmentState::Configured(profile) => Some(profile.clone()),
            _ => self
                .session
                .verified_environment
                .as_ref()
                .map(|saved| saved.profile.clone()),
        };
        let backend_kind = self.backend_kind.clone();
        let deploy_dir = self
            .app
            .workspace
            .variables
            .get("DEPLOY_DIR_IMAGE")
            .map(PathBuf::from);
        let image = self.app.build.target.clone();
        let recipes = self
            .app
            .workspace
            .recipes
            .iter()
            .map(|recipe| recipe.name.clone())
            .collect();
        let (cancel, mut cancelled) = tokio::sync::oneshot::channel();
        let (progress_tx, progress) =
            tokio::sync::watch::channel(PlatformInspectionStage::Initialize);
        *request.inventory(&mut self.app) =
            PlatformInventoryState::Loading(PlatformInspectionStage::Initialize);
        self.render_scheduler
            .invalidate(crate::render_scheduler::RenderCause::State);
        let handle = tokio::spawn(async move {
            use PlatformInspectionStage as Stage;
            let stage = |next| {
                progress_tx.send_replace(next);
            };
            if let Err(message) =
                super::metadata_backend::metadata_backend_start_required(&backend_kind, false)
            {
                return failed_action(request, message.into());
            }
            let mut environment = match tokio::select! {
                _ = &mut cancelled => return failed_action(request, "inspection cancelled".into()),
                result = initialize_platform_profile(&build_dir, source_dir.as_deref(), profile) => result,
            } {
                Ok(environment) => environment,
                Err(error) => return failed_action(request, format!("{error:#}")),
            };
            stage(Stage::Connect);
            environment.insert("YOCTUI_BRIDGE_FAST_RECIPE_INSPECTION".into(), "1".into());
            let python = env::var("PYTHON").unwrap_or_else(|_| "python3".into());
            let mut backend = match tokio::select! {
                _ = &mut cancelled => return failed_action(request, "inspection cancelled".into()),
                result = spawn_configured_bridge(&python, build_dir, Some(environment)) => result,
            } {
                Ok(backend) => backend.with_platform_inspection_scope(),
                Err(error) => return failed_action(request, format!("{error:#}")),
            };
            let inspection = async {
                match request {
                    PlatformInspectionRequest::Kernel => {
                        inspect_kernel_workbench(deploy_dir, &mut backend, stage).await
                    }
                    PlatformInspectionRequest::Firmware => {
                        inspect_firmware_workbench(image, recipes, deploy_dir, &mut backend, stage)
                            .await
                    }
                }
            };
            let (action, completed) = tokio::select! {
                _ = &mut cancelled => (failed_action(request, "inspection cancelled".into()), false),
                action = inspection => (action, true),
                error = inspection_deadline(progress_tx.subscribe()) =>
                    (failed_action(request, error), false),
            };
            if matches!(action, Action::KernelLoaded(_) | Action::FirmwareLoaded(_)) {
                stage(Stage::ReleaseBridge);
            }
            let released = completed
                && tokio::time::timeout(Duration::from_secs(5), backend.shutdown())
                    .await
                    .is_ok_and(|result| result.is_ok());
            if !released {
                #[cfg(unix)]
                backend.interrupt_metadata().await;
            }
            action
        });
        self.platform_inspection_operation = Some(PlatformInspectionOperation {
            request,
            handle,
            cancel,
            progress,
        });
    }

    pub(super) async fn poll_platform_inspection(&mut self) -> bool {
        let Some(operation) = self.platform_inspection_operation.as_mut() else {
            return false;
        };
        if !operation.handle.is_finished() {
            let stage = *operation.progress.borrow_and_update();
            let inventory = operation.request.inventory(&mut self.app);
            if let PlatformInventoryState::Loading(current) = inventory
                && *current != stage
            {
                *current = stage;
                return true;
            }
            return false;
        }
        let operation = self
            .platform_inspection_operation
            .take()
            .expect("finished platform inspection operation");
        let action = match operation.handle.await {
            Ok(action) => action,
            Err(error) => failed_action(
                operation.request,
                format!("platform inspection task failed: {error}"),
            ),
        };
        let _ = compatibility_workspace_action(&mut self.app, action);
        true
    }

    pub(super) async fn stop_platform_inspection(&mut self) {
        if let Some(operation) = self.platform_inspection_operation.take() {
            let _ = operation.cancel.send(());
            let _ = operation.handle.await;
        }
    }
}

pub(crate) async fn initialized_platform_environment(
    build_dir: &Path,
    source_dir: Option<&Path>,
) -> Result<BTreeMap<String, String>> {
    initialize_platform_profile(build_dir, source_dir, None).await
}

async fn initialize_platform_profile(
    build_dir: &Path,
    source_dir: Option<&Path>,
    profile: Option<BuildEnvironmentProfile>,
) -> Result<BTreeMap<String, String>> {
    let profile = profile.filter(|profile| {
        profile.build_dir == build_dir
            || build_dir.canonicalize().is_ok_and(|build| profile.build_dir.canonicalize().is_ok_and(|selected| build == selected))
    }).or_else(|| match source_dir {
        Some(source) => daemon_commands::selected_build_environment_profile(build_dir, source),
            None => daemon_commands::daemon_build_environment_profile(build_dir),
    })
    .with_context(|| {
        format!(
            "cannot locate oe-init-build-env or init-build-env for the selected build directory {}. Check the Environment script in Build Environment",
            build_dir.display()
        )
    })?;
    let response = BuildEnvironmentAdapter::default()
        .initialize(profile)
        .await
        .context("could not initialize the selected build environment for platform inspection")?;
    let initialized_build = response
        .environment
        .get("BUILDDIR")
        .map(PathBuf::from)
        .and_then(|path| path.canonicalize().ok());
    anyhow::ensure!(
        initialized_build.as_ref() == Some(&response.profile.build_dir),
        "platform inspection initializer selected a different BUILDDIR"
    );
    Ok(response.environment)
}

// Hidden workspaces use normal lazy inspection when reopened. Never start a
// metadata query behind an unrelated screen or bypass the capability check.
fn take_menuconfig_refresh(app: &mut App) -> Option<PlatformInspectionRequest> {
    let (workbench, action) = match app.screen {
        Screen::Kernel if !app.kernel_debug.visible => (&mut app.kernel, Action::InspectKernel),
        Screen::Firmware => (&mut app.firmware, Action::InspectFirmware),
        _ => return None,
    };
    if !std::mem::take(&mut workbench.refresh_after_menuconfig)
        || !matches!(workbench.inventory, PlatformInventoryState::NotLoaded)
        || app.is_offline()
    {
        return None;
    }
    compatibility_workspace_action(app, action)
        .as_ref()
        .and_then(PlatformInspectionRequest::from_effect)
}

fn failed_action(request: PlatformInspectionRequest, message: String) -> Action {
    match request {
        PlatformInspectionRequest::Kernel => Action::KernelFailed(message),
        PlatformInspectionRequest::Firmware => Action::FirmwareFailed(message),
    }
}

#[cfg(test)]
#[path = "../tests/platform_inspection_environment.rs"]
mod tests;
