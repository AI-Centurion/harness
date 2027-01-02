//! Texts from an Android phone, as a device paired with its Google Messages app, through the helper in
//! `google-messages/`. Pairing takes the cookies of the phone's Google account.

use std::sync::mpsc::channel;
use std::time::Duration;

use serde_json::Value;
use tauri::WebviewWindow;

use super::helper::Service;
use super::helper_build::HelperSource;
use super::sign_in_window::{Handover, SignInWindow};

pub const GOOGLE_MESSAGES: Service = Service { id: "google_messages", name: "Google Messages", source: HelperSource::CargoPackage("harness-google-messages"), arguments: &["google_messages"], link_argument: Some("link"), environment: None };

pub static SIGN_IN: SignInWindow = SignInWindow {
    label: "google-sign-in",
    title: "Sign in to the phone's Google account",
    page: "https://accounts.google.com/AccountChooser?continue=https://messages.google.com/web/config",
    is_signed_in: |url| url.host_str() == Some("messages.google.com"),
    handover: Handover::Cookies {
        needed: &[("OSID", "messages.google.com"), ("SID", "google.com"), ("HSID", "google.com"), ("SSID", "google.com"), ("APISID", "google.com"), ("SAPISID", "google.com")],
        optional: &[("__Secure-1PSIDTS", "google.com")],
    },
    run_check: Some(run_check),
};

/// Google's check that a browser is asking, which it wants for some accounts. The script's promise cannot be awaited from
/// here, so the page keeps its result, as JSON text, until it is read.
fn run_check(window: &WebviewWindow, script: &str) -> Result<String, String> {
    window.eval(format!("window.harnessCheck = null; ({}).then((r) => {{ window.harnessCheck = JSON.stringify(r); }});", script.trim().trim_end_matches(';'))).map_err(|e| e.to_string())?;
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
