//! A development build on a Mac starts minimized to the Dock and leaves the focus where it was, as agents start these
//! builds while the user works. Set `OPEN_VARIABLE` to open the window as the installed app does.

use tauri::utils::config::WindowConfig;
use tauri::{App, Context, Manager, Wry};

/// When this environment variable is set and not empty, a development build's window opens normally.
const OPEN_VARIABLE: &str = "HARNESS_DEV_WINDOW_OPEN";

/// Whether this run starts minimized. Not on Linux, where a window created hidden stays hidden when minimized.
pub(crate) fn starts_minimized() -> bool {
    cfg!(all(debug_assertions, target_os = "macos"))
        && !std::env::var_os(OPEN_VARIABLE).is_some_and(|v| !v.is_empty())
}

/// The app's context, its windows created hidden when they start minimized, so none shows before `minimize`.
pub(crate) fn hide_until_minimized(mut context: Context<Wry>) -> Context<Wry> {
    if starts_minimized() {
        hide(&mut context.config_mut().app.windows);
    }
    context
}

fn hide(windows: &mut [WindowConfig]) {
    for window in windows {
        window.visible = false;
        window.focus = false;
    }
}

/// Puts the hidden windows in the Dock.
pub(crate) fn minimize(app: &App) {
    if !starts_minimized() {
        return;
    }
    for window in app.webview_windows().values() {
        if let Err(e) = window.minimize() {
            eprintln!("Could not minimize the window: {e}");
        }
    }
}

#[cfg(test)]
mod tests;
