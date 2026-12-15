use super::*;

#[test]
fn devwork_editor_atomic_save_preserves_permissions_and_detects_conflicts() {
    let directory = DevworkTempDir::new();
    let source = directory.0.join("main.c");
    fs::write(&source, "int main() { return 0; }\n").unwrap();
    let permissions = fs::metadata(&source).unwrap().permissions();
    let revision = TextAreaRevision::of("int main() { return 0; }\n");
    write_recipe_editor_file_atomically(
        &directory.0,
        &source,
        "int main() { return 1; }\n",
        revision,
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(&source).unwrap(),
        "int main() { return 1; }\n"
    );
    assert_eq!(
        fs::metadata(&source).unwrap().permissions().readonly(),
        permissions.readonly()
    );

    let error = write_recipe_editor_file_atomically(
        &directory.0,
        &source,
        "int main() { return 2; }\n",
        revision,
    )
    .unwrap_err();
    assert!(error.to_string().contains("changed on disk"));
    assert_eq!(
        fs::read_to_string(&source).unwrap(),
        "int main() { return 1; }\n"
    );
}

#[cfg(unix)]
#[test]
fn atomic_save_handles_long_private_filenames_and_external_growth() {
    use std::os::unix::fs::PermissionsExt;
    let directory = DevworkTempDir::new();
    let source = directory.0.join(format!("{}.bb", "a".repeat(248)));
    fs::write(&source, "old").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    write_recipe_editor_file_atomically(&directory.0, &source, "new", TextAreaRevision::of("old"))
        .unwrap();
    assert_eq!(fs::read_to_string(&source).unwrap(), "new");
    assert_eq!(
        fs::metadata(&source).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let external = "x".repeat(TEXTAREA_MAX_BYTES + 1);
    fs::write(&source, &external).unwrap();
    let err = write_recipe_editor_file_atomically(
        &directory.0,
        &source,
        "next",
        TextAreaRevision::of("new"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("changed on disk"));
    assert_eq!(fs::read_to_string(&source).unwrap(), external);
    assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
}
