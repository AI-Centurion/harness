//! Dictation into the app's text fields: swift/Dictation.swift records the microphone and turns speech into text with
//! Apple's SpeechAnalyzer, on this Mac. This module starts and ends its sessions and passes what each one reports to
//! the field's channel (src/dictation.tsx). Only the Mac app on macOS 26 or newer has it; the page learns that from
//! `PAGE_FLAG`, set before it loads.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde::Serialize;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

/// What a session tells its field.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Event {
    /// The microphone is on.
    Started,
    /// Everything heard so far, the words still being recognised included.
    Text { text: String },
    /// Why the session failed: a code the page has a message for, or macOS's description.
    Error { error: String },
    /// The session is over; nothing follows.
    Ended,
}

/// The event for a `Kind` number in Dictation.swift.
fn event(kind: i32, text: String) -> Option<Event> {
    match kind {
        0 => Some(Event::Started),
        1 => Some(Event::Text { text }),
        2 => Some(Event::Error { error: text }),
        3 => Some(Event::Ended),
        _ => None,
    }
}

type Listener = Box<dyn Fn(Event) + Send>;

/// Each session still running, by its id, with where its events go.
static LISTENERS: LazyLock<Mutex<HashMap<u64, Listener>>> = LazyLock::new(Mutex::default);

/// Hands `event` to session `id`'s listener; `Ended` is the last it gets.
fn deliver(listeners: &mut HashMap<u64, Listener>, id: u64, event: Event) {
    let ended = event == Event::Ended;
    if let Some(listener) = listeners.get(&id) {
        listener(event);
    }
    if ended {
        listeners.remove(&id);
    }
}

#[cfg(target_os = "macos")]
mod native {
    use std::ffi::{c_char, CStr, CString};

    use super::{deliver, event, LISTENERS};

    extern "C" {
        fn harness_dictation_supported() -> bool;
        fn harness_dictation_start(
            id: u64,
            language: *const c_char,
            report: extern "C" fn(u64, i32, *const c_char),
        );
        fn harness_dictation_finish(id: u64, keep: bool);
    }

    /// Called by Dictation.swift, on its own threads, for everything a session does.
    extern "C" fn report(id: u64, kind: i32, text: *const c_char) {
        // SAFETY: Dictation.swift passes a NUL-terminated string that lives until this returns.
        let text = unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned();
        if let Some(event) = event(kind, text) {
            deliver(
                &mut LISTENERS.lock().unwrap_or_else(|e| e.into_inner()),
                id,
                event,
            );
        }
    }

    pub fn supported() -> bool {
        // SAFETY: takes nothing and only asks macOS for its version.
        unsafe { harness_dictation_supported() }
    }

    pub fn start(id: u64, language: &str) -> Result<(), String> {
        let language = CString::new(language).map_err(|e| e.to_string())?;
        // SAFETY: Dictation.swift copies `language` before this returns, and `report` is a function, never freed.
        unsafe { harness_dictation_start(id, language.as_ptr(), report) };
        Ok(())
    }

    pub fn finish(id: u64, keep: bool) {
        // SAFETY: takes plain values.
        unsafe { harness_dictation_finish(id, keep) }
    }
}

#[cfg(not(target_os = "macos"))]
mod native {
    pub fn supported() -> bool {
        false
    }
    pub fn start(_: u64, _: &str) -> Result<(), String> {
        Ok(())
    }
    pub fn finish(_: u64, _: bool) {}
}

const UNSUPPORTED: &str = "Dictation needs the Mac app on macOS 26 or newer.";

/// Starts session `id` in `language` (a tag such as `en-GB`), ending any session still listening; `listener` gets
/// everything the session reports, `Ended` last.
pub(crate) fn start(
    id: u64,
    language: &str,
    listener: impl Fn(Event) + Send + 'static,
) -> Result<(), String> {
    if !native::supported() {
        return Err(UNSUPPORTED.into());
    }
    LISTENERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, Box::new(listener));
    native::start(id, language).inspect_err(|_| {
        LISTENERS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
    })
}

/// Ends session `id` if it is the one listening. With `keep`, the words still being recognised are reported first.
pub(crate) fn finish(id: u64, keep: bool) {
    native::finish(id, keep);
}

/// The name of the window property that tells the page it has dictation.
const PAGE_FLAG: &str = "__HARNESS_DICTATION__";

/// Sets `PAGE_FLAG` in the page before its scripts run, where this Mac has dictation.
pub(crate) fn page_flag() -> TauriPlugin<Wry> {
    let builder = Builder::new("dictation");
    if native::supported() {
        builder.js_init_script(format!("window.{PAGE_FLAG} = true;"))
    } else {
        builder
    }
    .build()
}

#[cfg(test)]
mod tests;
