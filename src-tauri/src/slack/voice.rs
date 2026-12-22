//! Learn my voice: the user's newest messages in public channels, never direct messages, group messages or private
//! channels, which the Slack voice writer (personas::SLACK_VOICE) turns into a guide to how the user writes.

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::format::readable;
use super::store::{self, Voice};
use super::{api, locked, people, token};
use crate::{personas, with_db, Db};

/// How many messages the guide is written from.
const WANTED: usize = 200;
/// Search pages of 100 to look through for them, as messages outside public channels are skipped.
const PAGES: u32 = 10;

/// Reads the user's messages, has the voice writer write the guide, and keeps it.
pub fn learn(app: &AppHandle) -> Result<Voice, String> {
    let db = app.state::<Db>();
    let token = token::access(&db)?;
    let samples = samples(&token)?;
    if samples.is_empty() {
        return Err("Slack found none of your messages in public channels.".into());
    }
    let v = locked::run(
        app,
        personas::SLACK_VOICE,
        "Learn your voice",
        &schema(),
        locked::Ask {
            message: &message(&samples),
            images: &[],
            folders: &[],
        },
    )?;
    let guide = api::text(&v["guide"]).trim().to_string();
    if guide.is_empty() {
        return Err("The voice writer wrote an empty guide.".into());
    }
    let voice = Voice {
        guide,
        messages: samples.len(),
        learned_at: token::now(),
    };
    with_db(&db, |c| store::save_voice(c, &voice))?;
    Ok(voice)
}

/// The text of the user's newest messages in public channels, newest first, at most WANTED.
fn samples(token: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for page in 1..=PAGES {
        let page = page.to_string();
        let fields = [
            ("query", "from:me"),
            ("sort", "timestamp"),
            ("sort_dir", "desc"),
            ("count", "100"),
            ("page", page.as_str()),
        ];
        let v = api::call("search.messages", Some(token), &fields)?;
        out.extend(public_texts(&v, &mut |user| people::name(token, user)));
        if out.len() >= WANTED || is_last_page(&v) {
            break;
        }
    }
    out.truncate(WANTED);
    Ok(out)
}

/// The readable text of each message in a `search.messages` answer that is in a public channel.
pub fn public_texts(v: &Value, name: &mut dyn FnMut(&str) -> String) -> Vec<String> {
    let matches = v["messages"]["matches"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    matches
        .iter()
        .filter(|m| in_public_channel(m))
        .map(|m| readable(&api::text(&m["text"]), name).trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Whether a search match is in a public channel: Slack must say the channel is not private, and nothing may say it
/// is a direct or group message.
pub fn in_public_channel(m: &Value) -> bool {
    let channel = &m["channel"];
    let direct =
        channel["is_im"] == true || channel["is_mpim"] == true || channel["is_group"] == true;
    channel["is_private"] == false
        && !direct
        && !matches!(m["type"].as_str(), Some("im" | "mpim" | "group"))
}

/// Whether a `search.messages` answer is its last page.
pub fn is_last_page(v: &Value) -> bool {
    let paging = &v["messages"]["paging"];
    paging["page"].as_i64().unwrap_or(1) >= paging["pages"].as_i64().unwrap_or(1)
}

/// The voice writer's message: the samples, each fenced off from the next.
pub fn message(samples: &[String]) -> String {
    let mut out = format!("{} of my Slack messages in public channels, newest first, between the markers:\n<<<MESSAGES\n", samples.len());
    for s in samples {
        out += &format!("{}\n---\n", s.replace("MESSAGES>>>", "MESSAGES> > >"));
    }
    out + "MESSAGES>>>\n"
}

/// The shape of the voice writer's answer.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "guide": { "type": "string" } },
        "required": ["guide"],
        "additionalProperties": false,
    })
}
