//! Sharing Harness with people on the tailnet: who is calling, invites, the owner's new devices, and the chat.
//! Who may run each command is in access.rs `LABELS`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};

use crate::access::{Access, Caller};
use crate::db::shared::{self, DeviceRequest, Paired};
use crate::{with_db, Db};

/// Who is using this window, for the read-only banner.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Whoami {
    access: Access,
    /// The caller's name: theirs for Read access, else the owner's.
    name: String,
    /// The name of the person signed in to Tailscale on this Mac; empty while phone access is off.
    owner: String,
    /// This Mac's name on the tailnet; empty while phone access is off.
    mac: String,
}

fn whoami_for(caller: Option<Caller>, owner: Option<crate::access::Peer>) -> Whoami {
    let owner = owner.unwrap_or_default();
    match caller {
        Some(c) => Whoami { access: Access::Read, name: c.name, owner: owner.name, mac: owner.device.name },
        None => Whoami { access: Access::Full, name: owner.name.clone(), owner: owner.name, mac: owner.device.name },
    }
}

/// The caller's access: Read for someone invited (remote.rs `call` names them as `caller`), Full for the owner.
#[tauri::command]
pub(crate) async fn whoami(app: AppHandle, caller: Option<Caller>) -> Result<Whoami, String> {
    Ok(whoami_for(caller, crate::remote::owner(&app).await))
}

/// Someone on the tailnet, for the Invite dialog.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Person {
    login: String,
    name: String,
    /// The name of the device they used last: an online one, or else the one last seen.
    device: String,
    /// One of their devices is online now.
    online: bool,
    /// When one of their devices was last online, when none is now.
    last_seen: Option<String>,
    invited: bool,
}

/// Everyone signed in to a device on the tailnet but the owner, read from `tailscale status --json`, and everyone
/// invited, by name. Devices nobody is signed in to (tagged devices) are left out.
fn people(status: &Value, invites: &[shared::Invite]) -> Vec<Person> {
    let user = |id: &Value| id.as_u64().map(|id| &status["User"][id.to_string()]);
    let owner = status["Self"]["UserID"].as_u64();
    let mut found: BTreeMap<String, Person> = BTreeMap::new();
    for device in status["Peer"].as_object().into_iter().flat_map(|p| p.values()) {
        let tagged = device["Tags"].as_array().is_some_and(|t| !t.is_empty());
        let Some(u) = user(&device["UserID"]).filter(|_| !tagged && device["UserID"].as_u64() != owner) else { continue };
        let Some(login) = u["LoginName"].as_str().filter(|l| !l.is_empty() && *l != "tagged-devices") else { continue };
        let online = device["Online"].as_bool() == Some(true);
        let seen = device["LastSeen"].as_str().filter(|t| !online && !t.starts_with("0001-")).map(String::from);
        let person = found.entry(login.into()).or_insert_with(|| Person {
            login: login.into(),
            name: u["DisplayName"].as_str().filter(|n| !n.is_empty()).unwrap_or(login).into(),
            device: String::new(),
            online: false,
            last_seen: None,
            invited: false,
        });
        let latest = if person.online { false } else { online || person.device.is_empty() || seen > person.last_seen };
        if latest {
            person.device = device["HostName"].as_str().unwrap_or_default().into();
        }
        person.online |= online;
        person.last_seen = if person.online { None } else { person.last_seen.take().max(seen) };
    }
    for invite in invites {
        let person = found.entry(invite.login.clone()).or_insert_with(|| Person {
            login: invite.login.clone(),
            name: invite.name.clone(),
            device: String::new(),
            online: false,
            last_seen: None,
            invited: true,
        });
        person.invited = true;
    }
    let mut list: Vec<Person> = found.into_values().collect();
    list.sort_by_key(|p| p.name.to_lowercase());
    list
}

/// Everyone on the tailnet the owner can invite, and everyone invited.
#[tauri::command(async)]
pub(crate) fn tailnet_people(db: State<Db>) -> Result<Vec<Person>, String> {
    let status: Value = serde_json::from_str(&crate::remote::tailscale(&["status", "--json"])?).map_err(|e| e.to_string())?;
    Ok(people(&status, &with_db(&db, shared::invites)?))
}

#[derive(Debug, Deserialize)]
pub(crate) struct Invitee {
    login: String,
    name: String,
}

/// Lets each of `people` read this Harness from their own devices on the tailnet.
#[tauri::command(async)]
pub(crate) fn invite_people(db: State<Db>, people: Vec<Invitee>) -> Result<(), String> {
    with_db(&db, |c| people.iter().try_for_each(|p| shared::invite(c, p.login.trim(), p.name.trim())))
}

/// Takes back an invite: their next request is refused.
#[tauri::command(async)]
pub(crate) fn remove_invite(db: State<Db>, login: String) -> Result<(), String> {
    with_db(&db, |c| shared::remove_invite(c, &login))
}

/// The owner's own devices: those paired with the token, and those that asked to read, with the answer.
#[derive(Debug, Serialize)]
pub(crate) struct Devices {
    paired: Vec<Paired>,
    requests: Vec<DeviceRequest>,
}

#[tauri::command(async)]
pub(crate) fn device_requests(db: State<Db>) -> Result<Devices, String> {
    with_db(&db, |c| Ok(Devices { paired: shared::paired_devices(c)?, requests: shared::device_requests(c)? }))
}

/// Answers a device of the owner's that asked to read: `read` or `refused`.
#[tauri::command(async)]
pub(crate) fn decide_device(db: State<Db>, id: String, access: String) -> Result<(), String> {
    with_db(&db, |c| shared::set_device_access(c, &id, &access))
}

/// Takes away a device's access: its pairing, and its answer, so it asks again next time.
#[tauri::command(async)]
pub(crate) fn remove_device(db: State<Db>, id: String) -> Result<(), String> {
    with_db(&db, |c| {
        shared::unpin_device(c, &id)?;
        shared::forget_device(c, &id)
    })
}

#[cfg(test)]
mod tests;
