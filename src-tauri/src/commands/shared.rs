//! Sharing Harness with people on the tailnet: who is calling, invites, the owner's new devices, and the chat.
//! Who may run each command is in access.rs `LABELS`.

use serde::Serialize;
use tauri::AppHandle;

use crate::access::{Access, Caller};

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

#[cfg(test)]
mod tests;
