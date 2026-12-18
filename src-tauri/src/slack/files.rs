//! Images to and from Slack: downloading a message's image with the user token, and posting a reply with images
//! through Slack's external upload (get an upload URL, send the bytes there, then share the files in the thread).

use serde_json::{json, Value};

use super::api::{self, call, curl, quote, text};

/// The bytes of a file Slack keeps at `url` (a message file's `url_private`), fetched with the user token. Only Slack's
/// file host gets the token.
pub fn download(token: &str, url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://files.slack.com/") {
        return Err("This image is not on Slack's file host.".into());
    }
    curl(&download_config(token, url))
}

/// curl's config for a download: HTTPS only, no redirects followed, at most 60 seconds and as many bytes as
/// the attachments folder takes.
pub fn download_config(token: &str, url: &str) -> String {
    format!(
        "url = {}\nproto = \"=https\"\nmax-time = 60\nmax-filesize = {}\nsilent\nfail\nheader = {}\n",
        quote(url),
        crate::attachments::MAX,
        quote(&format!("Authorization: Bearer {token}"))
    )
}

/// Where a reply goes: a conversation, and the thread in it when the reply is not to the conversation itself.
pub struct Place<'a> {
    pub channel: &'a str,
    pub thread_ts: Option<&'a str>,
}

/// An image to post: the name Slack shows and the absolute path of its saved copy.
pub struct Upload<'a> {
    pub name: &'a str,
    pub path: &'a str,
}

/// Posts `text` as the user at `place`, with `images` attached when there are any.
pub fn post(token: &str, place: &Place, text: &str, images: &[Upload]) -> Result<(), String> {
    if images.is_empty() {
        return api::post_message(token, place.channel, text, place.thread_ts);
    }
    let ids = images
        .iter()
        .map(|image| upload(token, image))
        .collect::<Result<Vec<_>, _>>()?;
    let files = Value::from(
        ids.iter()
            .zip(images)
            .map(|(id, image)| json!({"id": id, "title": image.name}))
            .collect::<Vec<_>>(),
    )
    .to_string();
    let mut fields = vec![("files", files.as_str()), ("channel_id", place.channel)];
    fields.extend(place.thread_ts.map(|ts| ("thread_ts", ts)));
    if !text.is_empty() {
        fields.push(("initial_comment", text));
    }
    call("files.completeUploadExternal", Some(token), &fields).map(|_| ())
}

/// Sends one image to Slack, unshared yet; its file id.
fn upload(token: &str, image: &Upload) -> Result<String, String> {
    let length = std::fs::metadata(image.path)
        .map_err(|_| "An image to post is no longer on the Mac.")?
        .len()
        .to_string();
    let v = call(
        "files.getUploadURLExternal",
        Some(token),
        &[("filename", image.name), ("length", &length)],
    )?;
    let (url, id) = (text(&v["upload_url"]), text(&v["file_id"]));
    if !url.starts_with("https://files.slack.com/") || id.is_empty() {
        return Err("Slack did not give a place to send the image.".into());
    }
    curl(&send_config(&url, image.path))
        .map_err(|_| "Could not send the image to Slack.".to_string())?;
    Ok(id)
}

/// curl's config to send a file's bytes to an upload URL; the URL carries its own authorisation, so no token is sent.
pub fn send_config(url: &str, path: &str) -> String {
    format!(
        "url = {}\nproto = \"=https\"\nmax-time = 120\nsilent\nfail\ndata-binary = {}\n",
        quote(url),
        quote(&format!("@{path}"))
    )
}
