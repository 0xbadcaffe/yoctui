use crate::client_runtime::replica::{
    clear_accepted_submission_notification, command_result_notification,
};
use yoctui_protocol::daemon::{CommandOutcome, CommandResult, ProtocolErrorCode, RequestId};

#[test]
fn accepted_requests_defer_to_typed_daemon_activity() {
    let result = CommandResult {
        request_id: RequestId(7),
        outcome: CommandOutcome::Accepted,
    };

    assert_eq!(command_result_notification(result), None);
}

#[test]
fn rejected_requests_remain_visible() {
    let result = CommandResult {
        request_id: RequestId(8),
        outcome: CommandOutcome::Rejected {
            code: ProtocolErrorCode::Conflict,
            message: "another request is active".into(),
            current_generation: 4,
        },
    };

    assert_eq!(
        command_result_notification(result),
        Some("Daemon request 8 was rejected: another request is active".into())
    );
}

#[test]
fn accepted_input_does_not_erase_an_unrelated_status_message() {
    let mut app = yoctui_model::App::new(16, 4096);
    for message in [
        "Daemon connection was interrupted",
        "Request 458 submitted to the Yoctui daemon.",
        "Build request 460 submitted to the Yoctui daemon.",
    ] {
        app.notification = Some(message.into());
        assert!(!clear_accepted_submission_notification(
            &mut app,
            RequestId(459)
        ));
        assert_eq!(app.notification.as_deref(), Some(message));
    }
    assert!(clear_accepted_submission_notification(
        &mut app,
        RequestId(460)
    ));
    assert!(app.notification.is_none());
}
