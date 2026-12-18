//! The saved switches, the pairing token, and what the Pair phone dialog shows.

use super::*;

/// What the Pair phone dialog shows.
#[derive(serde::Serialize)]
pub struct Status {
    /// Phone access.
    pub(super) on: bool,
    /// The address to open on the phone; None while the server is not running.
    pub(super) url: Option<String>,
    /// The HTTPS address, from which the phone can install the app; None when it could not be set up.
    pub(super) https_url: Option<String>,
    pub(super) https_error: Option<String>,
    pub(super) token: String,
    pub(super) error: Option<String>,
}

/// The saved switches and the pairing token.
pub(super) struct Switches {
    pub(super) phone: bool,
    pub(super) sharing: bool,
    pub(super) token: String,
}

impl Switches {
    /// Whether the server listens on the Tailscale address.
    pub(super) fn listening(&self) -> bool {
        self.phone || self.sharing
    }
}

pub(super) fn read(c: &Connection) -> Result<Switches, String> {
    Ok(Switches {
        phone: db::get_setting(c, ON)?.as_deref() == Some("true"),
        sharing: sharing_on(c)?,
        token: db::get_setting(c, TOKEN)?.unwrap_or_default(),
    })
}

/// Sharing with the people invited: on unless switched off in Settings.
pub fn sharing_on(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, SHARING)?.as_deref() != Some("false"))
}

/// Phone access is switched on but the server is not listening, so the phone cannot connect (the status orb).
pub fn phone_cut_off(app: &AppHandle) -> bool {
    with_db(&app.state::<Db>(), read).is_ok_and(|s| s.phone)
        && app
            .state::<Remote>()
            .server
            .lock()
            .is_ok_and(|s| s.ip.is_none())
}

/// 128 bits from the OS random source, as hex.
// The token is the phone server's only access control: never make it shorter.
pub fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
