use super::*;

#[test]
fn build_authority_loss_retires_every_nonterminal_task_without_faking_failure() {
    let mut app = App::new(10, 1_000);
    app.build.status = BuildStatus::Parsing;
    app.build.target = Some("core-image-minimal".into());
    app.build.total = Some(400);
    app.build.completed = 28;
    let active = TaskInfo::active(
        TaskId("busybox:do_compile".into()),
        "busybox".into(),
        "do_compile".into(),
    );
    let mut queued = TaskInfo::active(
        TaskId("systemd:do_package".into()),
        "systemd".into(),
        "do_package".into(),
    );
    queued.state = TaskState::Queued;
    app.tasks.insert(active.id.clone(), active);
    app.tasks.insert(queued.id.clone(), queued);

    assert_eq!(app.waiting_task_count(), 370);
    assert_eq!(
        update(
            &mut app,
            Action::BuildAuthorityLost {
                message: "daemon socket closed".into(),
            },
        ),
        None
    );

    assert_eq!(app.build.status, BuildStatus::Lost);
    assert!(app.tasks.is_empty());
    assert_eq!(app.waiting_task_count(), 0);
    assert_eq!(app.completed_tasks.len(), 2);
    assert!(
        app.completed_tasks
            .iter()
            .all(|task| task.task.state == TaskState::Lost && !task.success)
    );
    assert_eq!(
        app.build.errors, 0,
        "transport loss is not a BitBake failure"
    );
    assert!(app.build_history.is_empty());
    assert!(
        app.notification
            .as_deref()
            .is_some_and(|message| message.contains("Reconnecting to the daemon"))
    );
    app.observe_daemon(false, std::time::UNIX_EPOCH);
    assert!(app.notification.is_some());
    app.observe_daemon(true, std::time::UNIX_EPOCH);
    assert!(app.notification.is_none());
    assert_eq!(app.build.status, BuildStatus::Lost);
    app.notification = Some("Keep this message".into());
    app.observe_daemon(true, std::time::UNIX_EPOCH);
    assert_eq!(app.notification.as_deref(), Some("Keep this message"));
}
