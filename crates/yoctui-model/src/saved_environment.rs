//! Reviewed environment loading; archives never supply live execution authority.
use crate::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedEnvironmentMode {
    Start,
    Attach { instance: [u8; 16] },
    Restart { instance: [u8; 16] },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedEnvironmentPlan {
    pub edited_profile: bool,
    pub profile: BuildEnvironmentProfile,
    pub target: String,
    pub machine: Option<String>,
    pub mode: SavedEnvironmentMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedEnvironmentState {
    pub generation: u64,
    pub preparing: bool,
    pub loading: bool,
    pub plan: Option<SavedEnvironmentPlan>,
    pub error: Option<String>,
    pub review_screen: Option<Screen>,
    pub previous_environment: Option<BuildEnvironmentState>,
    pub requested_profile: Option<BuildEnvironmentProfile>,
    pub profile_instance: Option<DaemonModelInstanceId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedEnvironmentAction {
    Begin,
    BeginProfile(BuildEnvironmentProfile),
    Prepared {
        generation: u64,
        result: Result<SavedEnvironmentPlan, String>,
    },
    Confirm,
    Cancel,
    Finished {
        generation: u64,
        result: Result<BuildEnvironmentProfile, String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedEnvironmentRequest {
    PrepareProfile {
        generation: u64,
        profile: BuildEnvironmentProfile,
    },
    Prepare {
        generation: u64,
        record: SavedBuild,
    },
    Load {
        generation: u64,
        plan: SavedEnvironmentPlan,
    },
}

pub(crate) fn reduce_saved_environment(
    app: &mut App,
    action: SavedEnvironmentAction,
) -> Option<Effect> {
    match action {
        SavedEnvironmentAction::BeginProfile(profile) => {
            if app.active_dialog().is_some()
                || app.saved_builds.environment.preparing
                || app.saved_builds.environment.loading
            {
                return None;
            }
            if let Err(error) = profile.validate() {
                app.notification = Some(error.to_string());
                return None;
            }
            let previous = app.build_environment.clone();
            app.build_environment = BuildEnvironmentState::Configured(profile.clone());
            let state = &mut app.saved_builds.environment;
            state.generation = state.generation.checked_add(1)?;
            state.review_screen = Some(app.screen);
            state.previous_environment = Some(previous);
            state.requested_profile = Some(profile.clone());
            state.preparing = true;
            state.plan = None;
            state.error = None;
            // The operation center shows progress only while the check runs.
            // A persistent notification here would outlive a cancelled review.
            app.notification = None;
            Some(Effect::SavedEnvironment(
                SavedEnvironmentRequest::PrepareProfile {
                    generation: state.generation,
                    profile,
                },
            ))
        }
        SavedEnvironmentAction::Begin => {
            if app.active_dialog().is_some()
                || app.saved_builds.environment.preparing
                || app.saved_builds.environment.loading
            {
                return None;
            }
            let record = app
                .saved_builds
                .records
                .get(app.saved_builds.selection)?
                .clone();
            if app
                .notification
                .as_deref()
                .is_some_and(|message| message.starts_with("Load environment failed:"))
            {
                app.notification = None;
            }
            let state = &mut app.saved_builds.environment;
            state.generation = state.generation.checked_add(1)?;
            state.review_screen = Some(Screen::BuildHistory);
            state.previous_environment = None;
            state.requested_profile = None;
            state.preparing = true;
            state.plan = None;
            state.error = None;
            Some(Effect::SavedEnvironment(SavedEnvironmentRequest::Prepare {
                generation: state.generation,
                record,
            }))
        }
        SavedEnvironmentAction::Prepared { generation, result } => {
            if generation != app.saved_builds.environment.generation
                || !app.saved_builds.environment.preparing
            {
                return None;
            }
            app.saved_builds.environment.preparing = false;
            match result {
                Ok(plan)
                    if app.active_dialog().is_none()
                        && Some(app.screen) == app.saved_builds.environment.review_screen
                        && plan.edited_profile
                            == app.saved_builds.environment.requested_profile.is_some()
                        && app
                            .saved_builds
                            .environment
                            .requested_profile
                            .as_ref()
                            .is_none_or(|p| p == &plan.profile) =>
                {
                    app.saved_builds.environment.plan = Some(plan.clone());
                    open_dialog(app, Dialog::SavedEnvironmentReview(plan));
                    synchronize_focus(app);
                }
                Ok(_) => {
                    // No load was confirmed. Keep the active build usable even
                    // if the user navigated away while the check was pending.
                    discard_environment_review(app);
                    saved_environment_error(
                        app,
                        "Environment review interrupted by navigation or another dialog; return to its screen and retry loading.".into(),
                    );
                }
                Err(error) => saved_environment_error(app, error),
            }
            None
        }
        SavedEnvironmentAction::Confirm => {
            let Dialog::SavedEnvironmentReview(plan) = app.active_dialog()?.clone() else {
                return None;
            };
            if app.saved_builds.environment.plan.as_ref() != Some(&plan) {
                return None;
            }
            close_dialog(app);
            synchronize_focus(app);
            app.saved_builds.environment.loading = true;
            Some(Effect::SavedEnvironment(SavedEnvironmentRequest::Load {
                generation: app.saved_builds.environment.generation,
                plan,
            }))
        }
        SavedEnvironmentAction::Cancel => {
            if !matches!(app.active_dialog(), Some(Dialog::SavedEnvironmentReview(_))) {
                return None;
            }
            close_dialog(app);
            synchronize_focus(app);
            discard_environment_review(app);
            None
        }
        SavedEnvironmentAction::Finished { generation, result } => {
            if generation != app.saved_builds.environment.generation
                || !app.saved_builds.environment.loading
            {
                return None;
            }
            app.saved_builds.environment.loading = false;
            app.saved_builds.environment.plan = None;
            match result {
                Ok(profile) => {
                    app.build_environment = BuildEnvironmentState::Connected(profile.clone());
                    app.saved_builds.environment.profile_instance = app.daemon.instance_id;
                    app.saved_builds.browsing = false;
                    app.saved_builds.view = None;
                    let review_screen = app.saved_builds.environment.review_screen.take();
                    if app.active_dialog().is_none() && Some(app.screen) == review_screen {
                        let _ = update(app, Action::Open(Screen::Dashboard));
                    }
                    app.saved_builds.environment.previous_environment = None;
                    app.saved_builds.environment.requested_profile = None;
                    app.notification = Some(format!(
                        "Loaded environment {}. Select a target to start a new build; no saved job was replayed.",
                        profile.build_dir.display()
                    ));
                }
                Err(error) => saved_environment_error(app, error),
            }
            None
        }
    }
}

fn discard_environment_review(app: &mut App) {
    let state = &mut app.saved_builds.environment;
    state.plan = None;
    state.review_screen = None;
    state.requested_profile = None;
    if let Some(previous) = state.previous_environment.take() {
        app.build_environment = previous;
        app.refresh_image_targets();
    }
}

fn saved_environment_error(app: &mut App, error: String) {
    if let Some(profile) = app.saved_builds.environment.requested_profile.clone() {
        app.build_environment = BuildEnvironmentState::Failed {
            profile,
            message: error.clone(),
        };
    }
    app.notification = Some(format!("Load environment failed: {error}"));
    app.saved_builds.environment.error = Some(error);
}

/// Forget path-bound inspection results when a fresh daemon selects another
/// environment. Client preferences, saved archives, dialogs and generations stay.
pub fn clear_saved_environment_views(app: &mut App) {
    let fresh = App::new(app.logs.max_entries, app.logs.max_bytes);
    app.dependencies = None;
    app.dependency_graph = fresh.dependency_graph;
    app.dependency_graph_selection = None;
    app.dependency_graph_anchor = None;
    app.dependency_graph_collapsed.clear();
    app.signature_dump = fresh.signature_dump;
    app.signature_comparison = fresh.signature_comparison;
    app.signature_selection = None;
    app.signature_recipe = None;
    app.package_inventory = fresh.package_inventory;
    app.package_details.clear();
    app.package_selection = None;
    app.package_navigation.clear();
    app.image_artifacts = fresh.image_artifacts;
    app.image_artifact_selection = None;
    app.rootfs_composition = fresh.rootfs_composition;
    app.rootfs_group_selection = None;
    app.rootfs_package_selection = None;
    app.rootfs_package_drilled = false;
    app.rootfs_pie_frames = 0;
    app.rootfs_entry_selection = None;
    app.overview_image_size_history.clear();
    app.sdk_artifacts = fresh.sdk_artifacts;
    app.sdk_artifact_selection = None;
    app.sdk_tool_capability = fresh.sdk_tool_capability;
    app.test_capability = fresh.test_capability;
    app.result_tool_capability = fresh.result_tool_capability;
    app.test_results = fresh.test_results;
    app.test_result_selection = None;
    app.test_case_selection = None;
    app.test_comparison = fresh.test_comparison;
    app.test_junit_export = fresh.test_junit_export;
    app.security = fresh.security;
    app.qa = fresh.qa;
    app.maintenance = fresh.maintenance;
    app.qemu_capability = fresh.qemu_capability;
    app.pending_qemu_launch = false;
    app.wic_capability = fresh.wic_capability;
    app.pending_wic_create = false;
    app.wic_outputs = fresh.wic_outputs;
    app.wic_devices = fresh.wic_devices;
    app.wic_output_selection = None;
    app.wic_device_selection = None;
    app.kernel = fresh.kernel;
    let debug_generation = app.kernel_debug.generation.saturating_add(1);
    app.kernel_debug = fresh.kernel_debug;
    app.kernel_debug.generation = debug_generation;
    app.firmware = fresh.firmware;
    app.layer_relationships = None;
    app.recipe_sources.clear();
    app.recipe_metadata.clear();
    app.recipe_metadata_loading.clear();
    app.recipe_metadata_errors.clear();
    app.devtool_statuses.clear();
    app.devtool_status_loading.clear();
    app.variable_details.clear();
    app.variable_detail_loading.clear();
    app.variable_detail_errors.clear();
    app.layer_browser = None;
    app.project_profile = fresh.project_profile;
}

#[cfg(test)]
#[path = "tests/saved_environment.rs"]
mod tests;
