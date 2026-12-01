use super::*;

pub(super) fn reduce(app: &mut App, action: WorkbenchAction) -> Option<Effect> {
    use WorkbenchAction as W;
    match action {
        W::Menu => {
            app.focus = FocusTarget::Workspace;
            app.workbench.menu = Some(0);
        }
        W::MenuSelect(delta) => {
            app.workbench.menu = Some(shifted_index(
                app.workbench.menu.unwrap_or(0),
                delta,
                WORKBENCH_MENU.len(),
            ));
        }
        W::MenuActivate | W::MenuActivateAt(_) => {
            let selected = app.workbench.menu.take()?;
            let index = match action {
                W::MenuActivateAt(index) => index,
                _ => selected,
            };
            let command = match index {
                0 => W::Form(WorkbenchFormKind::AddFolder),
                1 => W::Form(WorkbenchFormKind::NewFile),
                2 => W::Form(WorkbenchFormKind::Recipe),
                3 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeBuild)),
                4 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevtoolModify)),
                5 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevtoolStatus)),
                6 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevshell)),
                7 => W::Terminal,
                8 => W::Changes,
                9 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevtoolPatch)),
                10 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevtoolFinish)),
                11 => W::RecipeAction(Box::new(Action::BeginSelectedRecipeDevtoolReset)),
                12 => W::Form(WorkbenchFormKind::Rename),
                13 => W::RemoveFolder,
                14 => W::Compile,
                15 => W::Utility(DevtoolUtilityCommand::Build),
                16 => W::Utility(DevtoolUtilityCommand::IdeSdk),
                17 => W::Debug,
                18 => W::ToggleBreakpoint,
                19 => W::ToggleWhitespace,
                20 => W::Tabs,
                21 => W::Form(WorkbenchFormKind::Find),
                22 => W::SearchMatch { backwards: false },
                23 => W::SearchMatch { backwards: true },
                24 => W::Focus(WorkbenchFocus::Files),
                25 => W::Focus(WorkbenchFocus::Editor),
                26 => W::Save,
                27 => W::CloseTab,
                28 => W::Sessions,
                _ => return None,
            };
            return super::reduce(app, command);
        }
        _ => unreachable!("Workbench menu router"),
    }
    None
}
