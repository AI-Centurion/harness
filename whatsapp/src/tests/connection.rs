use whatsapp_rust::types::events::{ConnectFailureReason, LoggedOut, LogoutMessage};

use crate::connection::logged_out_reason;

fn logged_out(on_connect: bool, reason: ConnectFailureReason, message: Option<LogoutMessage>) -> LoggedOut {
    LoggedOut::builder().on_connect(on_connect).reason(reason).maybe_logout_message(message).build()
}

#[test]
fn says_who_ended_the_link_and_why() {
    assert_eq!(logged_out_reason(&logged_out(false, ConnectFailureReason::LoggedOut, None)), "The phone removed this link: the device was removed");
    assert_eq!(logged_out_reason(&logged_out(true, ConnectFailureReason::AccountLocked, None)), "WhatsApp refused this link: the account is locked");
    assert_eq!(logged_out_reason(&logged_out(true, ConnectFailureReason::Generic, None)), "WhatsApp refused this link: Generic");
}

#[test]
fn whatsapps_own_words_come_first() {
    let header = LogoutMessage::builder().maybe_header(Some("Banned".into())).maybe_subtext(Some("Details".into())).build();
    assert_eq!(logged_out_reason(&logged_out(false, ConnectFailureReason::LoggedOut, Some(header))), "The phone removed this link: Banned");
    let subtext = LogoutMessage::builder().maybe_subtext(Some("Details".into())).build();
    assert_eq!(logged_out_reason(&logged_out(false, ConnectFailureReason::LoggedOut, Some(subtext))), "The phone removed this link: Details");
}
