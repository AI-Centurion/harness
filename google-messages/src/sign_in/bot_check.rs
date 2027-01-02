//! Google's bot check (PROTOCOL.md section 5): the script Harness runs on its sign-in page, and reading back what it
//! produced (HARNESS-EXCHANGE.md section 6).

use serde::Deserialize;

use super::sign_in_gaia::BotCheckAnswer;
use crate::transport::BrowserIdentity;

/// Resolves to {botguard_token: a JSON string of `ScriptResult`}.
pub const SCRIPT: &str = include_str!("bot_check.js");

pub const BLOCKED: &str = "Google's check blocked the sign-in. Use Google Messages on the phone for a while, then try again.";

#[derive(Deserialize, Default)]
#[serde(default)]
struct ScriptResult {
    token: String,
    salt: String,
    user_agent: String,
    sec_ch_ua: String,
    sec_ch_ua_mobile: String,
    sec_ch_ua_platform: String,
    error: String,
}

/// The answer in the script's result, with the browser it came from.
pub fn read_result(result: &str) -> Result<BotCheckAnswer, String> {
    let result: ScriptResult = serde_json::from_str(result).map_err(|_| BLOCKED.to_string())?;
    if !result.error.is_empty() {
        log::warn!("the bot check failed in the browser: {}", result.error);
        return Err(BLOCKED.into());
    }
    if result.token.is_empty() || result.salt.is_empty() {
        return Err(BLOCKED.into());
    }
    let user_agent = if result.user_agent.is_empty() {
        BrowserIdentity::default().user_agent
    } else {
        result.user_agent
    };
    let identity = BrowserIdentity {
        user_agent,
        sec_ch_ua: result.sec_ch_ua,
        sec_ch_ua_mobile: result.sec_ch_ua_mobile,
        sec_ch_ua_platform: result.sec_ch_ua_platform,
    };
    Ok(BotCheckAnswer {
        token: result.token,
        salt: result.salt,
        identity,
    })
}
