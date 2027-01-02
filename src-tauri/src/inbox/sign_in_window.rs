//! Linking a messaging account by signing in on the service's own website, in a window that keeps nothing once closed.
//! The website's cookies, or a token its page keeps, then go to the service's helper, which links the account with them.
//! Neither is logged, put in an error or shown.

mod handover;

use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::helper::Helper;
use super::MessagingEnabled;
pub use handover::Handover;

/// Google refuses to sign in a browser it does not know, and the webview's own name leaves out Safari.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Runs a script on the window's page and gives its result.
type PageCheck = fn(&WebviewWindow, &str) -> Result<String, String>;

pub struct SignInWindow {
    /// The window's name inside Harness.
    pub label: &'static str,
    pub title: &'static str,
    pub page: &'static str,
    /// Whether the window is at a page that shows only once the user has signed in.
    pub is_signed_in: fn(&Url) -> bool,
    pub handover: Handover,
    /// For a script the service may want run on its page before it links the account.
    pub run_check: Option<PageCheck>,
}

impl SignInWindow {
    /// Starts `helper` and links the account the user signs in to. How far it is, and why it failed, show in the helper's
    /// status. Does nothing while messaging is not enabled.
    pub fn link(&'static self, app: &AppHandle, helper: &'static Helper) {
        if !app.state::<MessagingEnabled>().0 || helper.is_running() {
            return;
        }
        helper.start(app);
        let app = app.clone();
        std::thread::spawn(move || {
            let result = self.sign_in(&app, helper);
            self.close(&app);
            if let Err(e) = result {
                // A cancelled sign-in has already ended the helper.
                if helper.is_running() {
                    helper.stop(Some(e));
                }
            }
        });
    }

    pub fn close(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window(self.label) {
            let _ = window.destroy();
        }
    }

    fn sign_in(&self, app: &AppHandle, helper: &Helper) -> Result<(), String> {
        let page = self.page.parse().map_err(|_| "The sign-in address is not valid.")?;
        let window = WebviewWindowBuilder::new(app, self.label, WebviewUrl::External(page))
            .title(self.title)
            .inner_size(520.0, 720.0)
            .center()
            .incognito(true)
            .user_agent(SAFARI)
            .build()
            .map_err(|e| e.to_string())?;
        let mut command = self.wait_for_handover(app, helper, &window)?;
        let _ = window.hide();
        command["type"] = json!("sign_in");
        let answer = ask_when_ready(helper, command)?;
        if let Some(script) = answer["script"].as_str() {
            let run_check = self.run_check.ok_or("The sign-in asks for a check Harness does not know.")?;
            helper.ask(json!({ "type": "sign_in_check", "result": run_check(&window, script)? }))?;
        }
        Ok(())
    }

    /// Waits for the user to sign in, which ends on the service's own page with its cookies set or its token kept.
    /// Gives what the sign_in command carries: `cookies` or `token`. Two-factor and captcha steps come before that page.
    fn wait_for_handover(&self, app: &AppHandle, helper: &Helper, window: &WebviewWindow) -> Result<Value, String> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(15 * 60) {
            std::thread::sleep(Duration::from_secs(1));
            if app.get_webview_window(self.label).is_none() || !helper.is_running() {
                return Err("The sign-in window was closed before the sign-in finished.".into());
            }
            if !window.url().is_ok_and(|url| (self.is_signed_in)(&url)) {
                continue;
            }
            if let Some(handed_over) = self.handover.collect(window)? {
                return Ok(handed_over);
            }
        }
        Err("The sign-in took too long. Try again.".into())
    }
}

/// Gives the helper `command` once it runs: its first build can take a few minutes.
fn ask_when_ready(helper: &Helper, command: Value) -> Result<Value, String> {
    while !helper.is_ready() {
        if !helper.is_running() {
            return Err(format!("The {} helper did not start.", helper.service.name));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    helper.ask(command)
}
