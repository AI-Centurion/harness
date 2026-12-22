//! Who is using a window, for the read-only banner and the chat.

use serde::Serialize;
use tauri::State;

use crate::access::{Access, Caller};
use crate::db::shared;
use crate::{with_db, Db};

#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Whoami {
    pub(super) access: Access,
    /// The caller's device key for Read and Guest access, else `shared::OWNER`: the author their chat lines carry.
    pub(super) login: String,
    /// The caller's name: theirs for Read and Guest access, else the owner's.
    pub(super) name: String,
    /// The name of this Mac's user.
    pub(super) owner: String,
    /// This Mac's name.
    pub(super) mac: String,
}

pub(super) fn whoami_for(
    caller: Option<Caller>,
    guest: bool,
    owner: String,
    mac: String,
) -> Whoami {
    match caller {
        Some(c) => {
            let access = if guest { Access::Guest } else { Access::Read };
            Whoami {
                access,
                login: c.login,
                name: c.name,
                owner,
                mac,
            }
        }
        None => Whoami {
            access: Access::Full,
            login: shared::OWNER.into(),
            name: owner.clone(),
            owner,
            mac,
        },
    }
}

/// The caller's access: Guest for someone invited, Read for the owner's own read-only devices (remote.rs `call` names
/// both as `caller`), Full for the owner.
#[tauri::command(async)]
pub(crate) fn whoami(db: State<Db>, caller: Option<Caller>) -> Result<Whoami, String> {
    let guest = match &caller {
        Some(c) => with_db(&db, |conn| shared::is_invited(conn, &c.login))?,
        None => false,
    };
    Ok(whoami_for(
        caller,
        guest,
        crate::remote::owner_name(),
        crate::remote::mac_name(),
    ))
}
