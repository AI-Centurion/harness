//! Texts from an Android phone, as a device paired with its Google Messages app, through the helper in
//! `message-bridges/`. Pairing takes the cookies of the phone's Google account, from a sign-in window of Harness's own
//! that keeps nothing once closed, or a QR code.

use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::helper::{Helper, Service};
use super::MessagingEnabled;

pub const GOOGLE_MESSAGES: Service = Service { id: "google_messages", name: "Google Messages", source: "message-bridges", arguments: &["google_messages"], link_argument: Some("link") };

const WINDOW: &str = "google-sign-in";
const SIGN_IN_PAGE: &str = "https://accounts.google.com/AccountChooser?continue=https://messages.google.com/web/config";
/// Google refuses to sign in a browser it does not know, and the webview's own name leaves out Safari.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// The cookies pairing needs, with the site each belongs to.
const COOKIES: [(&str, &str); 6] = [("OSID", "messages.google.com"), ("SID", "google.com"), ("HSID", "google.com"), ("SSID", "google.com"), ("APISID", "google.com"), ("SAPISID", "google.com")];
/// Sent too when the account has it.
const OPTIONAL_COOKIE: (&str, &str) = ("__Secure-1PSIDTS", "google.com");

/// Pairs a phone by `method`, "google" or "qr". How far it is, and why it failed, show in the helper's status.
/// Does nothing while messaging is not enabled.
pub fn link(app: &AppHandle, helper: &'static Helper, method: String) {
    if !app.state::<MessagingEnabled>().0 || helper.is_running() {
        return;
    }
    helper.start(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = if method == "qr" { ask_when_ready(helper, json!({ "type": "sign_in", "method": "qr" })).map(|_| ()) } else { sign_in(&app, helper) };
        close_window(&app);
        if let Err(e) = result {
            // A cancelled sign-in has already ended the helper.
            if helper.is_running() {
                helper.stop(Some(e));
            }
        }
    });
}

pub fn close_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.destroy();
    }
}

fn sign_in(app: &AppHandle, helper: &Helper) -> Result<(), String> {
    let page = SIGN_IN_PAGE.parse().map_err(|_| "The sign-in address is not valid.")?;
    let window = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(page))
        .title("Sign in to the phone's Google account")
        .inner_size(520.0, 720.0)
        .center()
        .incognito(true)
        .user_agent(SAFARI)
        .build()
        .map_err(|e| e.to_string())?;
    let cookies = wait_for_cookies(app, helper, &window)?;
    let _ = window.hide();
    let answer = ask_when_ready(helper, json!({ "type": "sign_in", "method": "google", "cookies": cookies }))?;
    if let Some(script) = answer["script"].as_str() {
        let result = run_check(&window, script)?;
        helper.ask(json!({ "type": "sign_in_check", "result": result }))?;
    }
    Ok(())
}

/// Waits for the user to sign in, which ends on the Google Messages page with its cookies set.
fn wait_for_cookies(app: &AppHandle, helper: &Helper, window: &WebviewWindow) -> Result<HashMap<String, String>, String> {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(15 * 60) {
        std::thread::sleep(Duration::from_secs(1));
        if app.get_webview_window(WINDOW).is_none() || !helper.is_running() {
            return Err("The sign-in window was closed before the sign-in finished.".into());
        }
        if window.url().ok().and_then(|u| u.host_str().map(String::from)).as_deref() != Some("messages.google.com") {
            continue;
        }
        let all = window.cookies().map_err(|e| e.to_string())?;
        let value =
            |(name, site): (&str, &str)| all.iter().find(|c| c.name() == name && c.domain().is_some_and(|d| d.trim_start_matches('.') == site)).map(|c| (name.to_string(), c.value().to_string()));
        let needed: HashMap<String, String> = COOKIES.into_iter().filter_map(value).collect();
        if needed.len() == COOKIES.len() {
            return Ok(needed.into_iter().chain(value(OPTIONAL_COOKIE)).collect());
        }
    }
    Err("The sign-in took too long. Try again.".into())
}

/// Google's check that a browser is asking, which it wants for some accounts. The script's promise cannot be awaited from
/// here, so the page keeps its result until it is read.
fn run_check(window: &WebviewWindow, script: &str) -> Result<String, String> {
    window.eval(format!("window.harnessCheck = null; ({}).then((r) => {{ window.harnessCheck = r.botguard_token; }});", script.trim().trim_end_matches(';'))).map_err(|e| e.to_string())?;
    for _ in 0..40 {
        std::thread::sleep(Duration::from_secs(1));
        let (result, received) = channel();
        window.eval_with_callback("window.harnessCheck", move |r| drop(result.send(r))).map_err(|e| e.to_string())?;
        let read = received.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
        if let Ok(Value::String(result)) = serde_json::from_str(&read) {
            return Ok(result);
        }
    }
    Err("Google's extra check did not finish. Try again.".into())
}

/// Gives the helper `command` once it runs: its first build can take a few minutes.
fn ask_when_ready(helper: &Helper, command: Value) -> Result<Value, String> {
    while !helper.is_ready() {
        if !helper.is_running() {
            return Err("The Google Messages helper did not start.".into());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    helper.ask(command)
}
