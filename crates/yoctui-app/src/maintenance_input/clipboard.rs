use super::*;
use yoctui_model::MAX_MAINTENANCE_TEXT_BYTES;

pub(crate) fn maintenance_text_value(dialog: &MaintenanceDialog) -> Option<String> {
    let mut value = None;
    edit_form_field(dialog, |text, _, _| {
        value = Some(text.clone());
        false
    });
    value
}

pub(crate) fn maintenance_text_paste(
    dialog: &MaintenanceDialog,
    text: &str,
) -> Result<Option<Action>, String> {
    let mut error = None;
    let action = edit_form_field(dialog, |value, limit, numeric| {
        if numeric && !text.bytes().all(|byte| byte.is_ascii_digit()) {
            error = Some("This field accepts only digits.".into());
            return false;
        }
        if value.len().saturating_add(text.len()) > limit {
            error = Some(format!("This field accepts at most {limit} bytes."));
            return false;
        }
        value.push_str(text);
        true
    });
    error.map_or(Ok(action), Err)
}

pub(super) fn maintenance_text_key(dialog: &MaintenanceDialog, key: Input) -> Option<Action> {
    match key {
        Input::Backspace => edit_form_field(dialog, |value, _, _| {
            value.pop();
            true
        }),
        Input::Char(character) if !character.is_control() => {
            maintenance_text_paste(dialog, character.encode_utf8(&mut [0; 4]))
                .ok()
                .flatten()
        }
        _ => None,
    }
}

fn edit_form_field(
    dialog: &MaintenanceDialog,
    edit: impl FnOnce(&mut String, usize, bool) -> bool,
) -> Option<Action> {
    let action = match dialog {
        MaintenanceDialog::ReadinessForm(draft) => {
            let mut next = draft.clone();
            let (value, numeric) = match next.field {
                MaintenanceReadinessField::Targets => (&mut next.targets, false),
                MaintenanceReadinessField::Output => (&mut next.output, false),
                MaintenanceReadinessField::Log => (&mut next.log, false),
                MaintenanceReadinessField::Timeout => (&mut next.timeout, true),
                MaintenanceReadinessField::Mode => return None,
            };
            if !edit(value, MAX_MAINTENANCE_TEXT_BYTES, numeric) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdateReadinessForm(next)
        }
        MaintenanceDialog::CleanupForm(draft) if draft.field == MaintenanceCleanupField::Jobs => {
            let mut next = draft.clone();
            if !edit(&mut next.jobs, 5, true) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdateCleanupForm(next)
        }
        MaintenanceDialog::PrServiceForm(draft) => {
            let mut next = draft.clone();
            if !edit(&mut next.file, MAX_MAINTENANCE_TEXT_BYTES, false) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdatePrServiceForm(next)
        }
        MaintenanceDialog::LockedCacheForm(draft) => {
            let mut next = draft.clone();
            let value = match next.field {
                MaintenanceLockedCacheField::LockedSignatures => &mut next.locked_signatures,
                MaintenanceLockedCacheField::InputCache => &mut next.input_cache,
                MaintenanceLockedCacheField::OutputCache => &mut next.output_cache,
                MaintenanceLockedCacheField::Filter => &mut next.filter,
            };
            if !edit(value, MAX_MAINTENANCE_TEXT_BYTES, false) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdateLockedCacheForm(next)
        }
        MaintenanceDialog::BuildHistoryForm(draft) => {
            let mut next = draft.clone();
            let value = match next.field {
                MaintenanceBuildHistoryField::FromRevision => &mut next.from_revision,
                MaintenanceBuildHistoryField::ToRevision => &mut next.to_revision,
                MaintenanceBuildHistoryField::ExcludePaths => &mut next.exclude_paths,
                _ => return None,
            };
            if !edit(value, MAX_MAINTENANCE_TEXT_BYTES, false) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdateBuildHistoryForm(next)
        }
        MaintenanceDialog::GitArchiveForm(draft) => {
            let mut next = draft.clone();
            let value = match next.field {
                MaintenanceGitArchiveField::DataDir => &mut next.data_dir,
                MaintenanceGitArchiveField::GitDir => &mut next.git_dir,
                MaintenanceGitArchiveField::BranchName => &mut next.branch_name,
                MaintenanceGitArchiveField::TagName => &mut next.tag_name,
                MaintenanceGitArchiveField::CommitSubject => &mut next.commit_subject,
                MaintenanceGitArchiveField::CommitBody => &mut next.commit_body,
                MaintenanceGitArchiveField::TagSubject => &mut next.tag_subject,
                MaintenanceGitArchiveField::TagBody => &mut next.tag_body,
                MaintenanceGitArchiveField::Exclusions => &mut next.exclusions,
                MaintenanceGitArchiveField::Notes => &mut next.notes,
                MaintenanceGitArchiveField::PushRemote => &mut next.push_remote,
                _ => return None,
            };
            if !edit(value, MAX_MAINTENANCE_TEXT_BYTES, false) {
                return None;
            }
            next.validation = None;
            MaintenanceAction::UpdateGitArchiveForm(next)
        }
        MaintenanceDialog::CleanupPhrase { preview, input } => {
            let mut input = input.clone();
            if !edit(&mut input, MAX_MAINTENANCE_TEXT_BYTES, false) {
                return None;
            }
            MaintenanceAction::UpdateCleanupPhrase {
                preview: preview.clone(),
                input,
            }
        }
        _ => return None,
    };
    Some(Action::Maintenance(action))
}
