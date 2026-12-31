use super::*;
use yoctui_protocol::daemon::{JobId, JobKind, JobSummary, LifecycleState};

#[tokio::test]
async fn crash_recovery_keeps_active_jobs_but_progress_does_not_resync_disk() {
    let state = yoctui_model::DaemonGlobalState::new(
        yoctui_model::DaemonModelInstanceId([8; 16]),
        1,
        "boot".into(),
        yoctui_model::DaemonStateLimits::default(),
    )
    .unwrap();
    let empty = yoctui_app::daemon_protocol_snapshot(&state);
    let mut current = empty.clone();
    let dir = tempfile::tempdir().unwrap();
    let paths = persist_paths_for(dir.path()).unwrap();
    let mut checkpoint = Checkpoint::new(DaemonPersistedState::capture(
        &empty,
        1,
        "boot".into(),
        vec![],
        PersistedPreferences::default(),
    ));
    current.sequence += 1;
    current.jobs.push(JobSummary {
        id: JobId(1),
        kind: JobKind::BitBakeBuild,
        label: "busybox".into(),
        lifecycle: LifecycleState::Connecting,
        progress_current: None,
        progress_total: None,
        exit_code: None,
    });
    for lifecycle in [LifecycleState::Connecting, LifecycleState::Running] {
        current.sequence += 1;
        current.jobs[0].lifecycle = lifecycle;
        checkpoint.poll(&current, &paths, "boot").await;
        checkpoint.finish().await;
        let saved = read_persisted_state(&paths).unwrap().unwrap();
        assert_eq!(saved.job_history, current.jobs);
        let (after, _) = recover_persisted_snapshot(empty.clone(), &saved, "new-boot");
        assert_eq!(after.jobs[0].lifecycle, LifecycleState::Lost);
        assert_eq!(after.jobs[0].exit_code, None);
    }
    current.sequence += 1;
    current.jobs[0].progress_current = Some(5);
    checkpoint.poll(&current, &paths, "boot").await;
    assert!(checkpoint.writing.is_none());
    current.sequence += 1;
    current.jobs[0].lifecycle = LifecycleState::Exited;
    current.jobs[0].exit_code = Some(0);
    checkpoint.poll(&current, &paths, "boot").await;
    checkpoint.finish().await;
    let saved = read_persisted_state(&paths).unwrap().unwrap();
    assert_eq!(
        recover_persisted_snapshot(empty, &saved, "new-boot").0.jobs,
        current.jobs
    );
}
