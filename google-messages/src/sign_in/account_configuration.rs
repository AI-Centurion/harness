//! The account configuration: who the cookies sign in, and this client's session ID (PROTOCOL.md 3.1).

use serde_json::Value;

use crate::client::Client;
use crate::client::relay_calls::GoogleCall;
use crate::transport::addresses::ACCOUNT_CONFIGURATION;
use crate::transport::headers::RequestKind;
use crate::wire::JsonFields;

pub struct AccountConfiguration {
    pub email: String,
    /// A UUID: this client's session ID.
    pub device_id: String,
}

pub fn fetch(client: &Client) -> Result<AccountConfiguration, String> {
    let call = GoogleCall {
        method: "GET",
        url: ACCOUNT_CONFIGURATION.into(),
        kind: RequestKind::Configuration,
        extra_headers: Vec::new(),
        body: Vec::new(),
        identity: None,
    };
    let response = client
        .call_google(&call)
        .map_err(|e| format!("Could not read the Google account: {}", e.for_user()))?;
    let parsed: Value = serde_json::from_slice(&response.body)
        .map_err(|_| "Google's account page was unreadable. Sign in again.".to_string())?;
    let account = JsonFields::new(&parsed).message(5);
    let configuration = AccountConfiguration {
        email: account.text(2),
        device_id: account.text(4),
    };
    if configuration.email.is_empty() || configuration.device_id.is_empty() {
        return Err("Google did not recognise the sign-in. Sign in again.".into());
    }
    Ok(configuration)
}
