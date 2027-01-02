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
        let handed_over = self.wait_for_handover(app, helper, &window)?;
        let _ = window.hide();
        let answer = ask_when_ready(helper, sign_in_command(handed_over))?;
        if let Some(script) = answer["script"].as_str() {
            let run_check = self.run_check.ok_or("The sign-in asks for a check Harness does not know.")?;
            helper.ask(json!({ "type": "sign_in_check", "result": run_check(&window, script)? }))?;
        }
        Ok(())
    }

    /// Waits for the user to sign in, which ends on the service's own page with its cookies set or its token kept.
    /// Gives what the sign_in command carries: `cookies` or `token`. Two-factor and captcha steps come before that page.
    fn wait_for_handover(&self, app: &AppHandle, helper: &Helper, window: &WebviewWindow) -> Result<Value, String> {
        let every_second = Repeat { pause: Duration::from_secs(1), limit: Duration::from_secs(15 * 60) };
        every_second.until_some(|| {
            if app.get_webview_window(self.label).is_none() || !helper.is_running() {
                return Err("The sign-in window was closed before the sign-in finished.".into());
            }
            if !window.url().is_ok_and(|url| (self.is_signed_in)(&url)) {
                return Ok(None);
            }
            self.handover.collect(window)
        })
    }
}

/// How often a step is tried again, and for how long.
struct Repeat {
    pause: Duration,
    limit: Duration,
}

impl Repeat {
    /// Tries `step` after each pause until it gives something or fails; fails once `limit` has passed.
    fn until_some<T>(&self, mut step: impl FnMut() -> Result<Option<T>, String>) -> Result<T, String> {
        let started = Instant::now();
        while started.elapsed() < self.limit {
            std::thread::sleep(self.pause);
            if let Some(found) = step()? {
                return Ok(found);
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

/// The helper's sign_in command, carrying the cookies or token the window handed over.
fn sign_in_command(mut handed_over: Value) -> Value {
    handed_over["type"] = json!("sign_in");
    handed_over
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sign_in_command_carries_what_the_window_handed_over() {
        let command = sign_in_command(json!({ "token": "made-up-token" }));
        assert_eq!(command, json!({ "type": "sign_in", "token": "made-up-token" }));
    }

    const QUICK: Repeat = Repeat { pause: Duration::from_millis(1), limit: Duration::from_millis(200) };

    #[test]
    fn a_step_is_tried_again_until_it_gives_something() {
        let mut tries = 0;
        let found = QUICK.until_some(|| {
            tries += 1;
            Ok((tries == 3).then_some("handed over"))
        });
        assert_eq!((found, tries), (Ok("handed over"), 3));
    }

    #[test]
    fn a_failed_step_ends_the_wait_with_its_error() {
        let found: Result<(), String> = QUICK.until_some(|| Err("The sign-in window was closed before the sign-in finished.".into()));
        assert_eq!(found.unwrap_err(), "The sign-in window was closed before the sign-in finished.");
    }

    #[test]
    fn the_wait_gives_up_once_its_limit_has_passed() {
        let found: Result<(), String> = Repeat { pause: Duration::from_millis(1), limit: Duration::from_millis(20) }.until_some(|| Ok(None));
        assert_eq!(found.unwrap_err(), "The sign-in took too long. Try again.");
    }

    #[test]
    fn a_helper_that_is_not_running_is_not_waited_for() {
        let helper = Helper::new(&super::super::discord::DISCORD);
        let asked = ask_when_ready(&helper, json!({ "type": "sign_in" }));
        assert_eq!(asked.unwrap_err(), "The Discord helper did not start.");
    }
}
