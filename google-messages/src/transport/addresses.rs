//! Where the helper sends its requests (PROTOCOL.md 2.1). The messaging host is the one of a client signed in with a
//! Google account.

macro_rules! registration {
    ($call:literal) => {
        concat!("https://instantmessaging-pa.clients6.google.com/$rpc/google.internal.communications.instantmessaging.v1.Registration/", $call)
    };
}

macro_rules! messaging {
    ($call:literal) => {
        concat!("https://instantmessaging-pa.clients6.google.com/$rpc/google.internal.communications.instantmessaging.v1.Messaging/", $call)
    };
}

pub const ACCOUNT_CONFIGURATION: &str = "https://messages.google.com/web/config";
pub const SIGN_IN: &str = registration!("SignInGaia");
pub const REFRESH_TOKEN: &str = registration!("RegisterRefresh");
pub const RECEIVE_MESSAGES: &str = messaging!("ReceiveMessages");
pub const SEND_MESSAGE: &str = messaging!("SendMessage");
pub const ACKNOWLEDGE: &str = messaging!("AckMessages");
/// Uploads start here, and downloads come from here.
pub const UPLOAD: &str = "https://instantmessaging-pa.googleapis.com/upload";
