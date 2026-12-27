use super::*;

#[test]
fn buildstats_prefers_latest_timed_run_and_keeps_missing_metrics_unknown() {
    let root = std::env::temp_dir().join(format!("yoctui-stats-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let stamp = "20261216115319";
    let dir = root.as_path().join(stamp).join("linux-xlnx-6.6.40-r0");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(root.as_path().join("20261227041619")).unwrap();
    fs::write(dir.join("do_compile"),"Started: 123.12\nElapsed time: 25.39 seconds\nrusage ru_maxrss: 16\nChild rusage ru_maxrss: 8192\nIO read_bytes: 11\nIO write_bytes: 20\nStatus: PASSED ").unwrap();
    fs::write(dir.join("do_fetch"), "Elapsed time: 4.25 seconds").unwrap();
    fs::write(dir.join("do_build"), "Elapsed time: NaN seconds").unwrap();
    let stats = load_buildstats(root.as_path(), None).unwrap();
    assert_eq!(stats.runs[stats.current], stamp);
    assert_eq!(stats.tasks.len(), 2);
    assert_eq!(stats.skipped, 1);
    let compile = &stats.tasks[0];
    assert_eq!(
        (compile.peak_kib, compile.io_bytes, compile.elapsed_ms),
        (Some(8192), Some(31), 25390)
    );
    assert_eq!(stats.tasks[1].peak_kib, None);
    assert!(
        load_buildstats(root.as_path(), Some("20261227041619"))
            .unwrap()
            .tasks
            .is_empty()
    );
    assert!(load_buildstats(root.as_path(), Some("../invalid")).is_err());
    fs::remove_dir_all(root).unwrap();
}
