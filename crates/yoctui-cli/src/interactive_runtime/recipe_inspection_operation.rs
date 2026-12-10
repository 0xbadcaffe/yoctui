use super::*;

#[derive(Clone, Copy)]
pub(super) enum RecipeMetadataFollowup {
    PatchReview,
    DependencyGraph,
}

#[derive(Clone)]
enum RecipeInspectionRequest {
    LayerRelationships,
    RefreshAfterBbmask(String),
    Metadata {
        recipe: String,
        followup: Option<RecipeMetadataFollowup>,
    },
    DependencyGraph {
        recipe: String,
        remain_on_recipes: bool,
    },
}

enum RecipeInspectionResult {
    LayerRelationships(std::result::Result<LayerRelationships, String>),
    RefreshAfterBbmask {
        actions: Vec<Action>,
        status: yoctui_model::OperationOutcome,
    },
    Metadata {
        recipe: String,
        followup: Option<RecipeMetadataFollowup>,
        result: std::result::Result<yoctui_model::RecipeMetadata, String>,
    },
    DependencyGraph {
        recipe: String,
        remain_on_recipes: bool,
        result: std::result::Result<yoctui_bitbake::DependencyGraphResponse, String>,
    },
}

type WorkerResult = (Box<dyn BitBakeBackend>, bool, RecipeInspectionResult);

pub(super) struct RecipeInspectionOperation {
    request: RecipeInspectionRequest,
    handle: tokio::task::JoinHandle<WorkerResult>,
}

impl InteractiveRuntime {
    pub(super) fn begin_recipe_metadata(
        &mut self,
        recipe: String,
        followup: Option<RecipeMetadataFollowup>,
    ) {
        self.begin_recipe_inspection(RecipeInspectionRequest::Metadata { recipe, followup });
    }

    pub(super) fn begin_recipe_dependency_graph(&mut self, recipe: String) {
        self.begin_recipe_inspection(RecipeInspectionRequest::DependencyGraph {
            recipe,
            remain_on_recipes: false,
        });
    }

    pub(super) fn begin_layer_relationships(&mut self) {
        self.begin_recipe_inspection(RecipeInspectionRequest::LayerRelationships);
    }

    pub(super) fn begin_bbmask_update(&mut self, value: String) {
        if self.configuration_write_pending() {
            self.operations.notice(
                "Update BBMASK".into(),
                yoctui_model::OperationOutcome::Failed(
                    "Another configuration write is in progress. Retry when it finishes.".into(),
                ),
            );
            return;
        }
        self.begin_recipe_inspection(RecipeInspectionRequest::RefreshAfterBbmask(value));
    }

    pub(super) fn configuration_write_pending(&self) -> bool {
        self.command_io
            .active
            .iter()
            .any(|job| job.label == command_io::WRITE_CONFIGURATION)
            || self
                .recipe_inspection_operation
                .as_ref()
                .is_some_and(|operation| {
                    matches!(
                        operation.request,
                        RecipeInspectionRequest::RefreshAfterBbmask(_)
                    )
                })
    }

    pub(super) fn inspection_progress(&self) -> Option<(&'static str, Screen)> {
        self.recipe_inspection_operation
            .as_ref()
            .map(|operation| match operation.request {
                RecipeInspectionRequest::Metadata { .. } => {
                    ("Inspect recipe metadata", Screen::Recipes)
                }
                RecipeInspectionRequest::DependencyGraph { .. } => {
                    ("Dependency graph", Screen::Dependencies)
                }
                RecipeInspectionRequest::LayerRelationships => {
                    ("Inspect layer relationships", Screen::Layers)
                }
                RecipeInspectionRequest::RefreshAfterBbmask(_) => {
                    ("Update BBMASK and refresh metadata", Screen::Bbmask)
                }
            })
    }

    fn begin_recipe_inspection(&mut self, request: RecipeInspectionRequest) {
        if self.recipe_inspection_operation.is_some() {
            self.fail_recipe_inspection(
                request,
                "another recipe inspection is already running".into(),
            );
            return;
        }

        let build_dir = self.session_build_dir.clone();
        let source_dir = self.app.workspace.source_dir.clone();
        let cancellation_timeout = self.cancellation_timeout;
        let authoritative = self.metadata_backend_authoritative;
        let native = self.daemon_attached;
        let placeholder: Box<dyn BitBakeBackend> = Box::new(ProcessBackend::new(build_dir.clone()));
        let mut backend = std::mem::replace(&mut self.backend, placeholder);
        let worker_request = request.clone();
        let handle = tokio::spawn(async move {
            let mut ready = authoritative;
            if !ready {
                let environment = match super::metadata_backend::initialized_metadata_environment(
                    &build_dir,
                    source_dir.as_deref(),
                )
                .await
                {
                    Ok(environment) => environment,
                    Err(error) => {
                        return (
                            backend,
                            false,
                            failed_result(worker_request, format!("{error:#}")),
                        );
                    }
                };
                match select_backend_with_environment(
                    Backend::Bridge,
                    build_dir.clone(),
                    Some(cancellation_timeout),
                    Some(environment),
                )
                .await
                {
                    Ok(replacement) => {
                        let _ = backend.shutdown().await;
                        backend = replacement;
                        ready = true;
                    }
                    Err(error) => {
                        return (
                            backend,
                            false,
                            failed_result(worker_request, format!("{error:#}")),
                        );
                    }
                }
            }
            let cleanup_request = worker_request.clone();
            let (result, connection_lost) = match worker_request {
                RecipeInspectionRequest::LayerRelationships => {
                    let result = backend.get_layer_relationships().await;
                    let connection_lost = result.as_ref().is_err_and(backend_connection_lost);
                    let result = result
                        .map(|layers| LayerRelationships {
                            layers: layers
                                .into_iter()
                                .map(|layer| LayerRelationship {
                                    name: layer.name,
                                    priority: layer.priority,
                                    compatible: layer.compatible,
                                    depends: layer.depends,
                                    overlays: layer.overlays,
                                    appends: layer.appends,
                                })
                                .collect(),
                        })
                        .map_err(|error| error.to_string());
                    (
                        RecipeInspectionResult::LayerRelationships(result),
                        connection_lost,
                    )
                }
                RecipeInspectionRequest::RefreshAfterBbmask(value) => {
                    let (actions, status) = crate::workspace_refresh::write_and_refresh(
                        &build_dir,
                        value,
                        backend.as_mut(),
                    )
                    .await;
                    (
                        RecipeInspectionResult::RefreshAfterBbmask { actions, status },
                        false,
                    )
                }
                RecipeInspectionRequest::Metadata { recipe, followup } => {
                    let result = backend.get_recipe_metadata(recipe.clone()).await;
                    let connection_lost = result.as_ref().is_err_and(backend_connection_lost);
                    (
                        RecipeInspectionResult::Metadata {
                            recipe,
                            followup,
                            result: result.map_err(|error| error.to_string()),
                        },
                        connection_lost,
                    )
                }
                RecipeInspectionRequest::DependencyGraph {
                    recipe,
                    remain_on_recipes,
                } => {
                    let result = backend.get_dependency_graph(recipe.clone()).await;
                    let connection_lost = result.as_ref().is_err_and(backend_connection_lost);
                    (
                        RecipeInspectionResult::DependencyGraph {
                            recipe,
                            remain_on_recipes,
                            result: result.map_err(|error| error.to_string()),
                        },
                        connection_lost,
                    )
                }
            };
            if native {
                let result = match native_metadata_scope::finish_query(
                    backend,
                    Ok(result),
                    native_metadata_scope::SHUTDOWN_TIMEOUT,
                )
                .await
                {
                    Ok(result) => result,
                    Err(error) => failed_result(cleanup_request, error.to_string()),
                };
                return (
                    Box::new(native_metadata_scope::NativeMetadataScope::new(
                        build_dir,
                        source_dir,
                        cancellation_timeout,
                    )) as Box<dyn BitBakeBackend>,
                    false,
                    result,
                );
            }
            if connection_lost {
                let _ = backend.shutdown().await;
                backend = Box::new(ProcessBackend::new(build_dir));
                ready = false;
            }
            (backend, ready, result)
        });
        self.recipe_inspection_operation = Some(RecipeInspectionOperation { request, handle });
    }

    pub(super) async fn poll_recipe_inspection(&mut self) -> bool {
        if !self
            .recipe_inspection_operation
            .as_ref()
            .is_some_and(|operation| operation.handle.is_finished())
        {
            return false;
        }
        let operation = self
            .recipe_inspection_operation
            .take()
            .expect("finished recipe inspection operation");
        match operation.handle.await {
            Ok((backend, authoritative, result)) => {
                self.backend = backend;
                self.metadata_backend_authoritative = authoritative;
                self.apply_recipe_inspection(result);
            }
            Err(error) => self.fail_recipe_inspection(
                operation.request,
                format!("recipe inspection task failed: {error}"),
            ),
        }
        true
    }

    fn apply_recipe_inspection(&mut self, result: RecipeInspectionResult) {
        match result {
            RecipeInspectionResult::LayerRelationships(result) => {
                self.operations.notice(
                    "Inspect layer relationships".into(),
                    command_io::outcome(&result),
                );
                match result {
                    Ok(layers) => {
                        let _ = compatibility_workspace_action(
                            &mut self.app,
                            Action::LayerRelationshipsLoaded(layers),
                        );
                    }
                    Err(message) => {
                        self.app.notification = Some(message);
                    }
                }
            }
            RecipeInspectionResult::RefreshAfterBbmask { actions, status } => {
                for action in actions {
                    let _ = update(&mut self.app, action);
                }
                self.operations
                    .notice("Update BBMASK and refresh metadata".into(), status);
            }
            RecipeInspectionResult::Metadata {
                recipe,
                followup,
                result,
            } => match result {
                Ok(metadata) => {
                    self.operations.notice(
                        "Inspect recipe metadata".into(),
                        yoctui_model::OperationOutcome::Succeeded,
                    );
                    let _ = compatibility_workspace_action(
                        &mut self.app,
                        Action::RecipeMetadataLoaded(metadata),
                    );
                    self.apply_recipe_metadata_followup(&recipe, followup);
                }
                Err(message) => self.fail_recipe_inspection(
                    RecipeInspectionRequest::Metadata { recipe, followup },
                    message,
                ),
            },
            RecipeInspectionResult::DependencyGraph {
                recipe,
                remain_on_recipes,
                result,
            } => match result {
                Ok(response) => {
                    let action = if response.limitations.is_empty() {
                        Action::DependencyGraphLoaded(response.graph)
                    } else {
                        Action::DependencyGraphPartial {
                            graph: response.graph,
                            limitations: response.limitations,
                        }
                    };
                    let _ = compatibility_workspace_action(&mut self.app, action);
                    if remain_on_recipes
                        && matches!(self.app.screen, Screen::Recipes | Screen::Dependencies)
                        && self
                            .app
                            .workspace
                            .recipes
                            .get(self.app.recipe_selection)
                            .is_some_and(|selected| selected.name == recipe)
                    {
                        self.app.screen = Screen::Recipes;
                    }
                }
                Err(message) => self.fail_recipe_inspection(
                    RecipeInspectionRequest::DependencyGraph {
                        recipe,
                        remain_on_recipes,
                    },
                    message,
                ),
            },
        }
    }

    fn apply_recipe_metadata_followup(
        &mut self,
        recipe: &str,
        followup: Option<RecipeMetadataFollowup>,
    ) {
        let selected_recipe = self
            .app
            .workspace
            .recipes
            .get(self.app.recipe_selection)
            .map(|selected| selected.name.as_str());
        if matches!(followup, Some(RecipeMetadataFollowup::PatchReview))
            && self.app.screen == Screen::Recipes
            && selected_recipe == Some(recipe)
        {
            let _ = compatibility_workspace_action(
                &mut self.app,
                Action::BeginSelectedRecipePatchReview,
            );
        } else if matches!(followup, Some(RecipeMetadataFollowup::DependencyGraph))
            && self.app.screen == Screen::Recipes
            && selected_recipe == Some(recipe)
        {
            let effect = compatibility_workspace_action(
                &mut self.app,
                Action::BeginSelectedRecipeDependencies,
            );
            if let Some(Effect::GetDependencies(recipe)) = effect {
                self.begin_recipe_inspection(RecipeInspectionRequest::DependencyGraph {
                    recipe,
                    remain_on_recipes: true,
                });
            }
        } else if followup.is_some() {
            self.app.notification = Some(format!(
                "Metadata for {recipe} loaded; the requested follow-up was not opened because the selection changed."
            ));
        }
    }

    fn fail_recipe_inspection(&mut self, request: RecipeInspectionRequest, message: String) {
        let action = match request {
            RecipeInspectionRequest::LayerRelationships
            | RecipeInspectionRequest::RefreshAfterBbmask(_) => {
                self.apply_recipe_inspection(failed_result(request, message));
                return;
            }
            RecipeInspectionRequest::Metadata { recipe, .. } => {
                self.operations.notice(
                    "Inspect recipe metadata".into(),
                    yoctui_model::OperationOutcome::Failed(message.clone()),
                );
                Action::RecipeMetadataFailed { recipe, message }
            }
            RecipeInspectionRequest::DependencyGraph { recipe, .. } => {
                Action::DependencyGraphFailed {
                    root: yoctui_model::DependencyNodeId::recipe(recipe),
                    message,
                }
            }
        };
        let _ = compatibility_workspace_action(&mut self.app, action);
    }

    pub(super) async fn stop_recipe_inspection(&mut self) {
        if let Some(operation) = self.recipe_inspection_operation.take() {
            operation.handle.abort();
            let _ = operation.handle.await;
        }
    }
}

fn failed_result(request: RecipeInspectionRequest, message: String) -> RecipeInspectionResult {
    match request {
        RecipeInspectionRequest::LayerRelationships => {
            RecipeInspectionResult::LayerRelationships(Err(message))
        }
        RecipeInspectionRequest::RefreshAfterBbmask(_) => {
            RecipeInspectionResult::RefreshAfterBbmask {
                actions: Vec::new(),
                status: yoctui_model::OperationOutcome::Failed(message),
            }
        }
        RecipeInspectionRequest::Metadata { recipe, followup } => {
            RecipeInspectionResult::Metadata {
                recipe,
                followup,
                result: Err(message),
            }
        }
        RecipeInspectionRequest::DependencyGraph {
            recipe,
            remain_on_recipes,
        } => RecipeInspectionResult::DependencyGraph {
            recipe,
            remain_on_recipes,
            result: Err(message),
        },
    }
}

fn backend_connection_lost(error: &yoctui_bitbake::BackendError) -> bool {
    matches!(
        error,
        yoctui_bitbake::BackendError::Process(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::ConnectionAborted
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::UnexpectedEof
            )
    )
}
