//! Bounded client-local reads for the Errors workspace source-log viewer.
use anyhow::{Context, Result, ensure};
use std::{fs, io::Read, path::PathBuf};

const MAX_ERROR_LOG_BYTES: u64 = 8 * 1024 * 1024;

fn read(path: &PathBuf) -> Result<String> {
    let metadata =
        fs::symlink_metadata(path).with_context(|| format!("cannot inspect {}", path.display()))?;
    ensure!(
        !metadata.file_type().is_symlink(),
        "source log is a symbolic link"
    );
    ensure!(metadata.is_file(), "source log is not a regular file");
    ensure!(
        metadata.len() <= MAX_ERROR_LOG_BYTES,
        "source log exceeds the 8 MiB viewer limit"
    );
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    fs::File::open(path)
        .with_context(|| format!("cannot open {}", path.display()))?
        .take(MAX_ERROR_LOG_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_ERROR_LOG_BYTES,
        "source log exceeds the 8 MiB viewer limit"
    );
    String::from_utf8(bytes).context("source log is not UTF-8 text")
}

pub(crate) async fn read_error_log(path: PathBuf) -> std::result::Result<String, String> {
    tokio::task::spawn_blocking(move || read(&path))
        .await
        .map_err(|error| format!("Source log reader failed: {error}"))?
        .map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "tests/error_log/mod.rs"]
mod tests;
