use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_EXECUTABLE: AtomicU64 = AtomicU64::new(1);

pub(crate) fn write_executable(path: &Path, body: &str) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let temporary = path.with_extension(format!(
            "yoctui-fixture-write-{}-{}",
            std::process::id(),
            NEXT_EXECUTABLE.fetch_add(1, Ordering::Relaxed)
        ));
        // Parallel tests fork while this fixture is being written. Even a
        // CLOEXEC writer inherited until exec can cause ETXTBSY after rename.
        // Open the file only in a short-lived child, then publish it atomically.
        // Pipe bytes so large fixtures are independent of argv limits.
        use std::io::Write;
        let mut writer = std::process::Command::new("/bin/sh")
            .args(["-c", r#"set -C; exec cat > "$1""#, "write-fixture"])
            .arg(&temporary)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let written = writer.stdin.take().unwrap().write_all(body.as_bytes());
        let status = writer.wait().unwrap();
        written.unwrap();
        assert!(status.success(), "could not create {}", temporary.display());
        let mut permissions = fs::metadata(&temporary).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&temporary, permissions).unwrap();
        fs::rename(temporary, path).unwrap();
    }
    #[cfg(not(unix))]
    fs::write(path, body).unwrap();
}
