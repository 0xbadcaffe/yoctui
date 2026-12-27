//! Read retained BitBake evidence without starting a cooker or touching deploy artifacts.
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use yoctui_model::{BuildStatsReport, TaskCost};

const MAX_FILES: usize = 32768;
const MAX_RUNS: usize = 64;

fn read(path: &Path) -> Option<String> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut data = String::new();
    fs::File::open(path)
        .ok()?
        .take(16384)
        .read_to_string(&mut data)
        .ok()?;
    Some(data)
}

fn number<'a>(data: &'a str, field: &str) -> Option<&'a str> {
    data.lines()
        .find_map(|l| l.strip_prefix(field)?.split_whitespace().next())
}

fn millis(data: &str, key: &str) -> Option<u64> {
    let n = number(data, key)?.parse::<f64>().ok()?;
    (n.is_finite() && (0.0..1e12).contains(&n)).then(|| (1000. * n).round() as u64)
}

fn parse(recipe: &str, task: &str, data: &str) -> Option<TaskCost> {
    let integer = |key: &str| number(data, key)?.parse::<u64>().ok();
    let peak_kib = integer("rusage ru_maxrss:").max(integer("Child rusage ru_maxrss:"));
    let io_bytes = integer("IO read_bytes:")
        .zip(integer("IO write_bytes:"))
        .map(|(r, w)| r.saturating_add(w));
    Some(TaskCost {
        recipe: recipe.into(),
        task: task.into(),
        elapsed_ms: millis(data, "Elapsed time:")?,
        started_ms: millis(data, "Started:"),
        peak_kib,
        io_bytes,
        status: number(data, "Status:")
            .unwrap_or("unknown")
            .chars()
            .take(20)
            .collect(),
    })
}

fn list(path: &Path, directories: bool, limit: usize) -> Result<Vec<PathBuf>, String> {
    let items = fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut paths = items
        .flatten()
        .filter(|e| {
            e.file_type().is_ok_and(|ty| {
                if directories {
                    ty.is_dir()
                } else {
                    ty.is_file()
                }
            })
        })
        .map(|e| e.path())
        .take(limit)
        .collect::<Vec<_>>();
    paths.sort_unstable();
    Ok(paths)
}

pub fn load_buildstats(root: &Path, requested: Option<&str>) -> Result<BuildStatsReport, String> {
    let mut runs = list(root, true, MAX_FILES)?
        .into_iter()
        .filter_map(|p| {
            let s = p.file_name()?.to_str()?;
            (s.len() == 14 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.to_owned())
        })
        .collect::<Vec<_>>();
    runs.reverse();
    runs.truncate(MAX_RUNS);
    let mut report = BuildStatsReport {
        runs,
        ..Default::default()
    };
    let mut budget = MAX_FILES;
    for (i, stamp) in report.runs.iter().enumerate() {
        if requested.is_some_and(|name| name != stamp) {
            continue;
        }
        let run = root.join(stamp);
        report.wall_time_ms =
            read(&run.join("build_stats")).and_then(|txt| millis(&txt, "Elapsed time:"));
        report.current = i;
        'recipes: for dir in list(&run, true, budget + 1)? {
            let Some(recipe) = dir.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if recipe.chars().any(char::is_control) {
                continue;
            }
            let Ok(files) = list(&dir, false, budget + 1) else {
                report.skipped += 1;
                continue;
            };
            for path in files {
                let Some(name) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|n| n.starts_with("do_") && !n.chars().any(char::is_control))
                else {
                    continue;
                };
                if budget == 0 {
                    report.truncated = true;
                    break 'recipes;
                }
                budget -= 1;
                if let Some(row) = read(&path).and_then(|txt| parse(recipe, name, &txt)) {
                    report.tasks.push(row);
                } else {
                    report.skipped += 1;
                }
            }
        }
        if !report.tasks.is_empty() || requested.is_some() || report.truncated {
            return Ok(report);
        }
        // Menuconfig, metadata-only and no-op invocations can have an empty run.
        report.skipped = 0;
    }
    Err(format!(
        "No timed tasks in {}. Enable buildstats in USER_CLASSES and run a build.",
        root.display()
    ))
}

#[cfg(test)]
#[path = "tests/buildstats.rs"]
mod tests;
