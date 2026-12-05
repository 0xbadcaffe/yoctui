use super::*;

#[test]
fn client_partial_write_forces_reconnect_before_another_frame() {
    let (mut connection, mut peer) = event_pair();
    connection.server_mode = false;
    connection
        .set_write_timeout(Some(Duration::from_millis(20)))
        .unwrap();

    // Force a partial send by keeping the peer unread while the buffer fills.
    assert!(matches!(
        connection.send(&"x".repeat(3 * 1024 * 1024)),
        Err(IpcError::Timeout(_))
    ));
    peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
    let mut prefix = [0; 4];
    peer.read_exact(&mut prefix).unwrap();
    assert!(u32::from_be_bytes(prefix) > 1024 * 1024);
    assert!(matches!(
        connection.is_readable(),
        Err(IpcError::Disconnected)
    ));
    assert!(matches!(
        connection.send(&ClientMessage::Pong { nonce: 31 }),
        Err(IpcError::Disconnected)
    ));
}
