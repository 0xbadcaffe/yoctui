use super::*;

#[tokio::test]
async fn oversized_process_line_is_truncated_and_stream_continues() {
    let (mut writer, reader) = tokio::io::duplex(MAX_PROCESS_LINE_BYTES + 2);
    let (sender, mut receiver) = tokio::sync::mpsc::channel(2);
    let reader_task = tokio::spawn(read_output(reader, sender));
    writer
        .write_all(&vec![b'x'; MAX_PROCESS_LINE_BYTES + 1])
        .await
        .unwrap();
    writer.write_all(b"\nnext line\n").await.unwrap();
    drop(writer);
    reader_task.await.unwrap();
    assert!(
        receiver
            .recv()
            .await
            .unwrap()
            .message
            .ends_with("[line truncated]")
    );
    assert_eq!(receiver.recv().await.unwrap().message, "next line");
}

#[tokio::test]
async fn oversized_log_keeps_the_same_prefix_when_a_previous_line_shifts_the_buffer() {
    let mut input = b"NOTE: start\n".to_vec();
    input.extend(std::iter::repeat_n(b'x', MAX_PROCESS_LINE_BYTES - 1));
    input.extend_from_slice(b"Zextra\nWARNING: still here");
    let (tx, mut rx) = tokio::sync::mpsc::channel(3);
    read_output(&input[..], tx).await;
    assert_eq!(rx.recv().await.unwrap().message, "NOTE: start");
    let long = rx.recv().await.unwrap().message;
    assert_eq!(long.find('Z'), Some(MAX_PROCESS_LINE_BYTES - 1));
    assert!(long.ends_with("Z [line truncated]"));
    assert_eq!(rx.recv().await.unwrap().severity, Severity::Warning);
}
