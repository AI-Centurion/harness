//! What Harness needs of the relay link to start a run that reaches this Mac.

use super::*;

/// What a run is told to reach this Mac, and the secret its key is made from. Only the secret is secret.
pub(crate) struct RunnerAccess {
    pub(crate) relay_origin: String,
    pub(crate) room: String,
    pub(crate) mac_key: String,
    pub(crate) runner_secret: String,
}

pub(crate) fn runner_access(app: &AppHandle) -> Result<RunnerAccess, String> {
    let relay_origin = relay_origin(app).ok_or("Set up the relay first, in Settings → Remote connection.")?;
    let keys = keys(app)?;
    let secret = with_db(&app.state::<Db>(), run_secret)?;
    Ok(RunnerAccess { relay_origin, room: keys.room.clone(), mac_key: keys.noise_public.clone(), runner_secret: b64url(&secret) })
}

/// Has the link to the relay look again at whether a run needs it.
pub(crate) fn link_for_runs(app: &AppHandle) {
    app.state::<Remote>().changed.send_replace(());
}
