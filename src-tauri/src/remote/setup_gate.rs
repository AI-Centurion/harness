//! The check that the Mac's first-start setup is done, before a browser may run anything.

use super::*;

/// The one answer to a browser while the Mac's first-start setup is not finished; the loader shows it.
pub(super) const SETTING_UP: &str = "Harness on the Mac is still being set up. Try again once that is done.";

/// Whether the Mac's setup is finished. Until it is, this runs the Mac window's own check, one at a time and at most
/// every 2 seconds, so the answer does not depend on the window polling (it stops when hidden to the tray or before
/// it first loads). A tunnel that opens during a check waits for it.
pub(super) async fn setup_done(app: &AppHandle) -> bool {
    // When the last check finished.
    static LAST: tokio::sync::Mutex<Option<Instant>> = tokio::sync::Mutex::const_new(None);
    // A headless development copy has no window to show the setup page in; its browser is let in to finish setting up.
    if crate::setup::done() || crate::dev_mode::headless() {
        return true;
    }
    let mut last = LAST.lock().await;
    // Found by the check this tunnel waited for, or by the Mac window's.
    if crate::setup::done() {
        return true;
    }
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
        return false;
    }
    let _ = crate::commands::terminals::setup_check(app.state::<Db>()).await;
    *last = Some(Instant::now());
    crate::setup::done()
}
