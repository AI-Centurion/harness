//! Creating the GitHub App from a manifest: Harness opens GitHub's page with the App's name and permissions filled in,
//! GitHub sends the browser back with a one-time code, and the code is traded for the App's id and private key.
//! https://docs.github.com/en/apps/sharing-github-apps/registering-a-github-app-from-a-manifest

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::app::{github, save_app};
use super::workflow::organization;
use crate::oauth::{self, callback, callback::Redirect, pkce};
use crate::{with_db, Db};

const PORTS: [u16; 3] = [53702, 53703, 53704];
static REDIRECT: Redirect = Redirect { service: "GitHub", activity: "setup", ports: &PORTS, path: "/github-app" };
/// The page that sends the manifest: GitHub takes it only as a form, which a link cannot send.
const START_PATH: &str = "/create-github-app";

/// How long Harness waits for the user to create the App on GitHub's page.
const WAIT: Duration = Duration::from_secs(10 * 60);

/// The number of the latest creation. A cancel or a newer creation raises it, which ends the wait of an older one.
static LATEST: AtomicU64 = AtomicU64::new(0);

/// What Harness keeps of GitHub's answer, which also holds a client secret and a webhook secret. No Debug, so the key
/// is never printed.
#[derive(Deserialize)]
pub(super) struct CreatedApp {
    pub(super) id: u64,
    pub(super) slug: String,
    pub(super) pem: String,
}

/// Has the user create an App for the owner of the repository in `folder` in the browser, saves its id and key, and
/// opens the page that installs it; the App's id.
pub(crate) fn create_app(app: &AppHandle, db: &Db, folder: &Path) -> Result<String, String> {
    let creation = LATEST.fetch_add(1, Ordering::SeqCst) + 1;
    let organization = organization(folder)?;
    let mut listener = callback::bind(&REDIRECT)?;
    let state = pkce::random_token()?;
    let manifest = manifest(&state[..6], &listener.redirect_uri());
    let start = listener.serve_start_page(START_PATH, start_page(organization.as_deref(), &state, &manifest));
    let open = |url: String| app.opener().open_url(url, None::<&str>).map_err(|e| format!("Could not open the browser: {e}"));
    open(start)?;
    let query = listener.wait(Instant::now() + WAIT, || LATEST.load(Ordering::SeqCst) != creation)?;
    let created = exchange(&code(&query, &state)?)?;
    let app_id = created.id.to_string();
    with_db(db, |c| save_app(c, &app_id, &created.pem))
        .map_err(|e| format!("GitHub created the App {}, but its key could not be saved. Delete it on GitHub and try again. {e}", created.slug))?;
    open(format!("https://github.com/apps/{}/installations/new", oauth::encode(&created.slug)))?;
    Ok(app_id)
}

/// Stops a creation that is waiting for the browser.
pub(crate) fn cancel_app_creation() {
    LATEST.fetch_add(1, Ordering::SeqCst);
}

/// The App as GitHub's page shows it. `suffix` keeps its name unique, as GitHub asks; without hook attributes it has no
/// webhook.
pub(super) fn manifest(suffix: &str, redirect_uri: &str) -> Value {
    json!({
        "name": format!("Harness tasks {suffix}"),
        "url": format!("https://github.com/{}", crate::tools::HARNESS_REPO),
        "redirect_url": redirect_uri,
        "public": false,
        "default_permissions": { "contents": "write", "pull_requests": "write", "actions": "read", "checks": "read" },
    })
}

/// A page that sends `manifest` to GitHub's "create app" page, the organisation's when there is one, as soon as it opens.
pub(super) fn start_page(organization: Option<&str>, state: &str, manifest: &Value) -> String {
    let account = organization.map(|o| format!("organizations/{}/", oauth::encode(o))).unwrap_or_default();
    let manifest = manifest.to_string().replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    format!(
        "<!doctype html><meta charset=utf-8><title>Harness</title><body style=\"font:16px -apple-system,sans-serif;margin:4em\">\
<form method=post action=\"https://github.com/{account}settings/apps/new?state={state}\">\
<input type=hidden name=manifest value=\"{manifest}\"><button>Continue to GitHub</button></form>\
<script>document.forms[0].submit()</script>"
    )
}

/// The one-time code GitHub sent the browser back with, once its state is this creation's.
pub(super) fn code(query: &HashMap<String, String>, state: &str) -> Result<String, String> {
    if query.get("state").map(String::as_str) != Some(state) {
        return Err("GitHub's answer did not belong to this setup, so it was ignored. Try again.".into());
    }
    query.get("code").filter(|c| !c.is_empty()).cloned().ok_or_else(|| "GitHub sent the browser back without a code.".into())
}

fn exchange(code: &str) -> Result<CreatedApp, String> {
    created_app(github(None, &format!("/app-manifests/{}/conversions", oauth::encode(code)), Some(""))?)
}

/// The error leaves out what serde says, which can quote the answer.
pub(super) fn created_app(answer: Value) -> Result<CreatedApp, String> {
    serde_json::from_value(answer).map_err(|_| "GitHub's answer did not hold the new App's id and key.".into())
}
