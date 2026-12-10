//! Write and refresh BBMASK while the metadata worker owns the backend.
use super::*;
use yoctui_model::OperationOutcome;

pub(crate) async fn write_and_refresh(
    build_dir: &Path,
    value: String,
    backend: &mut dyn BitBakeBackend,
) -> (Vec<Action>, OperationOutcome) {
    if let Err(error) = write_bbmask(build_dir, value).await {
        return (Vec::new(), OperationOutcome::Failed(error.to_string()));
    }
    let workspace = match backend.inspect_workspace().await {
        Ok(workspace) => workspace,
        Err(error) => {
            return (
                Vec::new(),
                OperationOutcome::Partial(format!(
                    "BBMASK was saved, but workspace refresh failed: {error}"
                )),
            );
        }
    };
    let mut actions = vec![Action::WorkspaceLoaded(workspace)];
    let mut errors = Vec::new();
    match backend.list_recipes(None).await {
        Ok(recipes) => actions.push(Action::RecipesLoaded(recipes)),
        Err(error) => errors.push(format!("Recipes unavailable: {error}")),
    }
    match backend.list_layers().await {
        Ok(layers) => actions.push(Action::LayersLoaded(layers)),
        Err(error) => errors.push(format!("Layers unavailable: {error}")),
    }
    let outcome = if errors.is_empty() {
        OperationOutcome::Succeeded
    } else {
        OperationOutcome::Partial(errors.join(". "))
    };
    (actions, outcome)
}
