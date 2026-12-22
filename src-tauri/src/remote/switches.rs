//! The saved switches, and what the Pair phone dialog and Settings show.

use super::*;

/// What the Pair phone dialog and Settings show.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Phone access.
    pub(super) on: bool,
    pub(super) sharing: bool,
    pub(super) relay: LinkStatus,
    /// The address of the relay; None until one is set up.
    pub(super) relay_origin: Option<String>,
    pub(super) own_relay: own_relay::Status,
}

/// The saved switches.
pub(super) struct Switches {
    pub(super) phone: bool,
    pub(super) sharing: bool,
}

impl Switches {
    /// Whether this Mac keeps its link to the relay.
    pub(super) fn linked(&self) -> bool {
        self.phone || self.sharing
    }
}

pub(super) fn read(c: &Connection) -> Result<Switches, String> {
    Ok(Switches {
        phone: db::get_setting(c, ON)?.as_deref() == Some("true"),
        sharing: sharing_on(c)?,
    })
}

/// Sharing with the people invited: on unless switched off in Settings.
pub fn sharing_on(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, SHARING)?.as_deref() != Some("false"))
}

/// The switches and the link as they are now.
pub fn status(app: &AppHandle) -> Result<Status, String> {
    let (switches, own) = with_db(&app.state::<Db>(), |c| Ok((read(c)?, own_relay::status(c))))?;
    Ok(Status {
        on: switches.phone,
        sharing: switches.sharing,
        relay: link_status(app),
        relay_origin: relay_origin(app),
        own_relay: own,
    })
}

/// After a switch is saved: closes every tunnel, so each gets in again only as the switches now allow, and makes the
/// link read the switches again, so it connects or stops.
pub fn switched(app: &AppHandle) -> Result<Status, String> {
    let remote = app.state::<Remote>();
    remote.cut_off();
    remote.changed.send_replace(());
    status(app)
}

/// Phone access is switched on but this Mac is not in its room on the relay, and has not just started connecting, so
/// the phone cannot connect (the status orb).
pub fn phone_cut_off(app: &AppHandle) -> bool {
    with_db(&app.state::<Db>(), read).is_ok_and(|s| s.phone) && link_status(app).cut_off()
}

/// With sharing off only the owner's devices with full access get in: the people invited, and the owner's devices
/// that read, are refused, and nobody is asked about.
pub(super) fn unshared(decision: Decision, sharing: bool) -> Decision {
    match decision {
        Decision::Grant(Access::Read | Access::Guest) | Decision::Ask if !sharing => {
            Decision::Refuse
        }
        d => d,
    }
}

/// 128 bits from the OS random source, as hex: a secret for the Harness tools' server (tools/config.rs).
pub fn new_token() -> Result<String, String> {
    Ok(random_bytes::<16>()?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
