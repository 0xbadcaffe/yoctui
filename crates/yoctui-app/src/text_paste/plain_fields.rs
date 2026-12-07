//! Text fields that use character actions rather than a document editor.
use super::*;
use yoctui_model::*;

pub(super) fn dialog_field(dialog: &Dialog) -> Option<Target<'_>> {
    let (value, append): (&str, fn(char) -> Action) = match dialog {
        Dialog::TestLaunch(dialog) if dialog.editing => (
            match dialog.selected_field? {
                TestLaunchField::Selector => &dialog.draft.selector,
                TestLaunchField::Parallelism => &dialog.parallelism_input,
                _ => return None,
            },
            Action::AppendTestLaunchField,
        ),
        Dialog::TestResultImport(dialog) => (&dialog.input, Action::AppendTestResultImport),
        Dialog::TestJunitExport(dialog) => (
            &dialog.destination_input,
            Action::AppendTestJunitDestination,
        ),
        Dialog::SdkPublish(draft) => (&draft.destination, Action::AppendSdkPublishDestination),
        Dialog::SdkNative(dialog) if dialog.editing => (
            match dialog.selected_field {
                SdkNativeField::Workspace => &dialog.draft.extracted_root,
                SdkNativeField::Recipe => &dialog.draft.recipe,
                SdkNativeField::Tool => &dialog.draft.tool,
                SdkNativeField::Arguments => &dialog.arguments_input,
                SdkNativeField::Mode => return None,
            },
            Action::AppendSdkNativeField,
        ),
        Dialog::DevtoolDeploy(draft) => (&draft.target, Action::AppendDevtoolDeployTarget),
        Dialog::DevtoolUndeploy(draft) => (&draft.target, Action::AppendDevtoolUndeployTarget),
        Dialog::WicWritePhrase(dialog) => (&dialog.input, Action::AppendWicWritePhrase),
        Dialog::QemuLaunch(dialog) if dialog.editing => (
            match dialog.selected_field {
                QemuLaunchField::Kernel => &dialog.draft.kernel,
                QemuLaunchField::Rootfs => &dialog.draft.rootfs,
                QemuLaunchField::Memory => &dialog.draft.memory_mib,
                QemuLaunchField::ExtraArguments => &dialog.draft.extra_arguments,
                _ => return None,
            },
            Action::AppendQemuLaunchField,
        ),
        Dialog::ImageConsole(dialog) => (
            match dialog.selected_field {
                ImageConsoleField::Memory => &dialog.draft.memory_mib,
                ImageConsoleField::Host => &dialog.draft.host,
                ImageConsoleField::User => &dialog.draft.user,
                ImageConsoleField::Port => &dialog.draft.port,
                ImageConsoleField::IdentityFile => &dialog.draft.identity_file,
                _ => return None,
            },
            Action::AppendImageConsoleField,
        ),
        Dialog::WicCreate(dialog)
            if dialog.editing && dialog.selected_field == WicCreateField::OutputDirectory =>
        {
            (&dialog.draft.output_directory, Action::AppendWicCreateField)
        }
        Dialog::YoctoUtility(dialog) => {
            let (_, value, kind) = dialog.fields().into_iter().nth(dialog.selected_field)?;
            return (kind != YoctoUtilityFieldKind::Choice).then_some(Target::Utility(value));
        }
        _ => return None,
    };
    Some(Target::Single(value, append))
}

pub(super) fn terminal_field(app: &App) -> Option<Target<'_>> {
    match app.terminal.mode {
        TerminalWorkbenchMode::Search => Some(Target::Single(
            &app.terminal.query,
            Action::TerminalAppendSearch,
        )),
        TerminalWorkbenchMode::Rename => Some(Target::Single(
            &app.terminal.rename,
            Action::TerminalAppendRename,
        )),
        _ => None,
    }
}

pub(super) fn workspace_field(app: &App) -> Option<Target<'_>> {
    let (value, append): (&str, fn(char) -> Action) = match app.screen {
        Screen::Tasks if app.task_filter_editing => {
            let value = match app.task_filter_field {
                TaskFilterField::Recipe => &app.task_filters.recipe,
                TaskFilterField::Task => &app.task_filters.task,
                TaskFilterField::Worker => &app.task_filters.worker,
            };
            (value, Action::AppendTaskFilter)
        }
        Screen::Logs if app.internal_logs.searching => {
            (&app.internal_logs.query, Action::AppendInternalLogQuery)
        }
        Screen::Logs if app.logs.searching => (&app.logs.query, Action::AppendLogQuery),
        Screen::Recipes
        | Screen::Devtool
        | Screen::Layers
        | Screen::Configuration
        | Screen::Images
            if app.metadata_searching =>
        {
            (&app.metadata_query, Action::AppendMetadataQuery)
        }
        Screen::Dependencies if app.dependency_graph_searching => (
            &app.dependency_graph_query,
            Action::AppendDependencyGraphQuery,
        ),
        Screen::Packages if app.package_searching => {
            (&app.package_query, Action::AppendPackageQuery)
        }
        Screen::Images if app.image_artifact_searching => {
            (&app.image_artifact_query, Action::AppendImageArtifactQuery)
        }
        Screen::Sdk if app.sdk_artifact_searching => {
            (&app.sdk_artifact_query, Action::AppendSdkArtifactQuery)
        }
        Screen::Testing if app.test_result_searching => {
            (&app.test_result_query, Action::AppendTestResultQuery)
        }
        Screen::Compatibility if app.compatibility_ui.searching => (
            &app.compatibility_ui.query,
            Action::AppendCompatibilityQuery,
        ),
        Screen::Security if app.security.searching => (&app.security.query, |c| {
            Action::Security(SecurityAction::AppendQuery(c))
        }),
        Screen::Qa if app.qa.searching => (&app.qa.query, |c| Action::Qa(QaAction::AppendQuery(c))),
        Screen::BuildEnvironment => {
            let draft = app
                .build_environment_draft
                .as_ref()
                .filter(|draft| draft.editing)?;
            let value = match draft.field {
                BuildEnvironmentField::Source => &draft.source,
                BuildEnvironmentField::Build => &draft.build,
                BuildEnvironmentField::Script => &draft.script,
            };
            (value, Action::AppendBuildEnvironmentField)
        }
        Screen::TerminalSessions => return terminal_field(app),
        _ => return None,
    };
    Some(Target::Single(value, append))
}
