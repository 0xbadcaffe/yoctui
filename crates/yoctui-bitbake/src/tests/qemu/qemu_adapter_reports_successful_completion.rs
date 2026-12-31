use super::*;

#[tokio::test]
async fn qemu_adapter_reports_successful_completion() {
    let (directory, _, command) = fixture_preview("success", "exit 0");
    let mut runner = QemuJobRunner::new(directory.clone());
    runner.start(command).await.unwrap();
    assert_eq!(
        runner.next_event().await.unwrap(),
        QemuRunnerEvent::Starting
    );
    assert_eq!(runner.next_event().await.unwrap(), QemuRunnerEvent::Started);
    assert_eq!(
        runner.next_event().await.unwrap(),
        QemuRunnerEvent::Completed { exit_code: 0 }
    );
    fs::remove_dir_all(directory).unwrap();
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn qemu_retries_a_temporarily_busy_executable_before_publishing_start() {
    let (directory, _, command) = fixture_preview("busy", "exit 0");
    let writer = fs::OpenOptions::new()
        .write(true)
        .open(&command.executable)
        .unwrap();
    let mut runner = QemuJobRunner::new(directory.clone());
    let release = async {
        tokio::task::yield_now().await;
        drop(writer);
    };
    let (started, ()) = tokio::join!(biased; runner.start(command), release);
    started.unwrap();
    assert_eq!(
        runner.next_event().await.unwrap(),
        QemuRunnerEvent::Starting
    );
    assert_eq!(runner.next_event().await.unwrap(), QemuRunnerEvent::Started);
    assert_eq!(
        runner.next_event().await.unwrap(),
        QemuRunnerEvent::Completed { exit_code: 0 }
    );
    fs::remove_dir_all(directory).unwrap();
}
