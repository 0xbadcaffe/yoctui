use super::*;

fn entry(text: &str, severity: Severity, seconds: u64) -> LogEntry {
    LogEntry {
        id: 0,
        severity,
        message: text.into(),
        recipe: None,
        task: None,
        path: None,
        timestamp: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        build: None,
        protected: false,
        diagnostic: None,
    }
}

#[test]
fn tail_width_tracks_eviction_duplicates_pause_and_clear() {
    let mut logs = LogState::new(3, 4096);
    logs.insert(entry("warn", Severity::Warning, 1));
    logs.insert(entry("ABCδΕ機器Δ", Severity::Info, 2));
    logs.insert(entry("12345678", Severity::Info, 3));
    assert_eq!(logs.window(2).maximum_horizontal_offset, 7);
    logs.insert(entry("end", Severity::Info, 4));
    assert_eq!(logs.maximum_horizontal_offset(), 7);
    logs.insert(entry("ok", Severity::Info, 5));
    let window = logs.window(2);
    assert_eq!(
        (
            window.start,
            window.selection,
            window.maximum_horizontal_offset
        ),
        (1, 2, 3)
    );
    assert_eq!(window.entries[1].message, "ok");
    logs.follow = false;
    logs.paused_len = Some(3);
    logs.insert(entry("long unseen message", Severity::Info, 6));
    let paused = logs.window(10);
    assert_eq!((paused.total, paused.maximum_horizontal_offset), (2, 3));
    assert_eq!(logs.selected().unwrap().message, "ok");
    logs.clear_entries();
    assert_eq!(logs.maximum_horizontal_offset(), 0);
    assert!(logs.window(usize::MAX).entries.is_empty());
}

#[test]
fn filtered_windows_still_use_the_newest_visible_timestamp_and_jump_target() {
    let mut logs = LogState::new(20, 4096);
    logs.insert(entry("new", Severity::Info, 100));
    logs.insert(entry("old entry", Severity::Info, 1));
    logs.time_range = LogTimeRange::LastMinute;
    assert_eq!(logs.visible_count(), 1);
    assert_eq!(logs.window(3).maximum_horizontal_offset, 2);
    logs.jump_target = Some(2);
    assert_eq!(logs.visible_count(), 2);
    logs.time_range = LogTimeRange::All;
    logs.query = "old".into();
    logs.jump_target = None;
    assert_eq!(logs.window(1).entries[0].message, "old entry");
    assert_eq!(logs.window(0).entries.len(), 0);
}
