use std::{path::Path, process::Command};

pub(super) fn isolated_daemon_command(binary: &Path, runtime: &Path, state: &Path) -> Command {
    let mut command = Command::new(binary);
    command
        .current_dir(runtime)
        .env("XDG_RUNTIME_DIR", runtime)
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", runtime.join("config"))
        .env("XDG_DATA_HOME", runtime.join("data"))
        .env_remove("BUILDDIR")
        .env_remove("YOCTUI_BUILD_DIR");
    command
}
