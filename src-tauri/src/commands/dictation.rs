//! The commands behind the microphone beside a text field (src/dictation.tsx); dictation.rs does the work.

use tauri::ipc::Channel;

use crate::dictation::{self, Event};

/// Starts dictation session `id` in `language`; `events` gets what is heard, until the session ends.
#[tauri::command(async)]
pub(crate) fn dictation_start(
    id: u64,
    language: String,
    events: Channel<Event>,
) -> Result<(), String> {
    dictation::start(id, &language, move |event| {
        let _ = events.send(event);
    })
}

/// Ends dictation session `id`. With `keep`, the words still being recognised reach the field first.
#[tauri::command(async)]
pub(crate) fn dictation_finish(id: u64, keep: bool) {
    dictation::finish(id, keep);
}
