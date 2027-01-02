//! Google's bot check (PROTOCOL.md section 5): the script Harness runs on its sign-in page, and reading back what it
//! produced (HARNESS-EXCHANGE.md section 6).

use serde::Deserialize;

use super::sign_in_gaia::BotCheckAnswer;
use crate::transport::BrowserIdentity;

/// An expression whose value is a promise of a `ScriptResult`.
pub const SCRIPT: &str = include_str!("bot_check.js");

pub const BLOCKED: &str = "Google's check blocked the sign-in. Use Google Messages on the phone for a while, then try again.";

/// What the script resolves to, which Harness passes on as JSON: `answer`, `salt` and `headers` when the check worked,
/// or `failure` when it did not.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ScriptResult {
    answer: String,
    salt: String,
    headers: BrowserHeaders,
    failure: String,
}

/// The browser's own headers, by header name.
#[derive(Deserialize, Default)]
#[serde(default)]
struct BrowserHeaders {
    #[serde(rename = "user-agent")]
    user_agent: String,
    #[serde(rename = "sec-ch-ua")]
    sec_ch_ua: String,
    #[serde(rename = "sec-ch-ua-mobile")]
    sec_ch_ua_mobile: String,
    #[serde(rename = "sec-ch-ua-platform")]
    sec_ch_ua_platform: String,
}

/// The answer in the script's result, with the browser it came from.
pub fn read_result(result: &str) -> Result<BotCheckAnswer, String> {
    let result: ScriptResult = serde_json::from_str(result).map_err(|_| BLOCKED.to_string())?;
    if !result.failure.is_empty() {
        log::warn!("the bot check failed in the browser: {}", result.failure);
        return Err(BLOCKED.into());
    }
    if result.answer.is_empty() || result.salt.is_empty() {
        return Err(BLOCKED.into());
    }
    let headers = result.headers;
    let user_agent = if headers.user_agent.is_empty() {
        BrowserIdentity::default().user_agent
    } else {
        headers.user_agent
    };
    let identity = BrowserIdentity {
        user_agent,
        sec_ch_ua: headers.sec_ch_ua,
        sec_ch_ua_mobile: headers.sec_ch_ua_mobile,
        sec_ch_ua_platform: headers.sec_ch_ua_platform,
    };
    Ok(BotCheckAnswer {
        token: result.answer,
        salt: result.salt,
        identity,
    })
}
