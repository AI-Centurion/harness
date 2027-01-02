//! Linking a messaging account by signing in on the service's own website, in a window that keeps nothing once closed.
//! The website's cookies then go to the service's helper, which links the account with them.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::webview::Cookie;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use super::helper::Helper;
use super::MessagingEnabled;

/// Google refuses to sign in a browser it does not know, and the webview's own name leaves out Safari.
const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// A cookie's name and the site it belongs to.
pub type CookieName = (&'static str, &'static str);

/// Runs a script on the window's page and gives its result.
type PageCheck = fn(&WebviewWindow, &str) -> Result<String, String>;

pub struct SignInWindow {
    /// The window's name inside Harness.
    pub label: &'static str,
    pub title: &'static str,
    pub page: &'static str,
    /// Whether the window is at a page that shows only once the user has signed in.
    pub is_signed_in: fn(&Url) -> bool,
    pub needed_cookies: &'static [CookieName],
    /// Sent too when the account has them.
    pub optional_cookies: &'static [CookieName],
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
        let cookies = self.wait_for_cookies(app, helper, &window)?;
        let _ = window.hide();
        let answer = ask_when_ready(helper, json!({ "type": "sign_in", "cookies": cookies }))?;
        if let Some(script) = answer["script"].as_str() {
            let run_check = self.run_check.ok_or("The sign-in asks for a check Harness does not know.")?;
            helper.ask(json!({ "type": "sign_in_check", "result": run_check(&window, script)? }))?;
        }
        Ok(())
    }

    /// Waits for the user to sign in, which ends on the service's own page with its cookies set.
    fn wait_for_cookies(&self, app: &AppHandle, helper: &Helper, window: &WebviewWindow) -> Result<HashMap<String, String>, String> {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(15 * 60) {
            std::thread::sleep(Duration::from_secs(1));
            if app.get_webview_window(self.label).is_none() || !helper.is_running() {
                return Err("The sign-in window was closed before the sign-in finished.".into());
            }
            if !window.url().is_ok_and(|url| (self.is_signed_in)(&url)) {
                continue;
            }
            if let Some(cookies) = self.pick_cookies(&window.cookies().map_err(|e| e.to_string())?) {
                return Ok(cookies);
            }
        }
        Err("The sign-in took too long. Try again.".into())
    }

    /// The cookies the helper wants, or None while a needed one is missing.
    fn pick_cookies(&self, all: &[Cookie]) -> Option<HashMap<String, String>> {
        let value = |(name, site): &CookieName| {
            let cookie = all.iter().find(|c| c.name() == *name && c.domain().is_some_and(|d| d.trim_start_matches('.') == *site))?;
            Some((name.to_string(), cookie.value().to_string()))
        };
        let mut picked = self.needed_cookies.iter().map(value).collect::<Option<HashMap<_, _>>>()?;
        picked.extend(self.optional_cookies.iter().filter_map(value));
        Some(picked)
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

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: SignInWindow = SignInWindow {
        label: "test",
        title: "Test",
        page: "https://chat.test",
        is_signed_in: |_| true,
        needed_cookies: &[("session", "chat.test"), ("user", "chat.test")],
        optional_cookies: &[("device", "chat.test")],
        run_check: None,
    };

    fn cookie(name: &'static str, value: &'static str, site: &'static str) -> Cookie<'static> {
        Cookie::build((name, value)).domain(site).build()
    }

    #[test]
    fn nothing_is_picked_while_a_needed_cookie_is_missing_or_another_sites() {
        assert_eq!(WINDOW.pick_cookies(&[cookie("session", "s", ".chat.test")]), None);
        assert_eq!(WINDOW.pick_cookies(&[cookie("session", "s", "chat.test"), cookie("user", "u", "other.test")]), None);
    }

    #[test]
    fn the_needed_cookies_are_picked_with_the_optional_ones_there_are_and_no_others() {
        let needed = [cookie("session", "s", ".chat.test"), cookie("user", "u", "chat.test"), cookie("advert", "a", "chat.test")];
        let picked = |all: &[(&str, &str)]| Some(all.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect());
        assert_eq!(WINDOW.pick_cookies(&needed), picked(&[("session", "s"), ("user", "u")]));
        let with_device: Vec<_> = needed.into_iter().chain([cookie("device", "d", "chat.test")]).collect();
        assert_eq!(WINDOW.pick_cookies(&with_device), picked(&[("session", "s"), ("user", "u"), ("device", "d")]));
    }
}
