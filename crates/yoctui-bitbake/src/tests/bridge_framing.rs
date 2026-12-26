use super::*;
use yoctui_protocol::{LineFramer, MAX_LINE_BYTES};

#[tokio::test]
async fn cancelling_a_read_preserves_partial_utf8_and_the_following_event() {
    let (mut writer, stream) = tokio::io::duplex(128);
    let mut reader = BufReader::with_capacity(7, stream);
    let mut framer = LineFramer::default();
    let prefix = b"{\"message\":\"\xe2";
    writer.write_all(prefix).await.unwrap();
    tokio::select! {
        biased;
        unexpected = read_bridge_line(&mut reader, &mut framer) => panic!("{unexpected:?}"),
        () = std::future::ready(()) => {}
    }
    assert_eq!(framer.pending_len(), prefix.len());
    writer.write_all(b"\x9c\x93\"}\n{}\n").await.unwrap();
    drop(writer);
    for expected in [r#"{"message":"✓"}"#, "{}"] {
        let line = read_bridge_line(&mut reader, &mut framer)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(line, expected.as_bytes());
    }
    assert!(
        read_bridge_line(&mut reader, &mut framer)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn partial_eof_and_oversize_have_distinct_errors() {
    let mut framer = LineFramer::default();
    let mut eof = &b"xyz"[..];
    assert!(matches!(
        read_bridge_line(&mut eof, &mut framer).await,
        Err(BackendError::Protocol(ProtocolError::Incomplete(3)))
    ));
    let mut framer = LineFramer::default();
    let mut oversized = vec![b'x'; MAX_LINE_BYTES + 1];
    oversized.extend_from_slice(b"\nok\n");
    let mut bytes = oversized.as_slice();
    assert!(matches!(
        read_bridge_line(&mut bytes, &mut framer).await,
        Err(BackendError::Protocol(ProtocolError::TooLarge))
    ));
    assert_eq!(
        read_bridge_line(&mut bytes, &mut framer)
            .await
            .unwrap()
            .unwrap(),
        b"ok"
    );
}
