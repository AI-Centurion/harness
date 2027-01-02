//! The one address Harness keeps for each person, and their names. The library keeps no address book, so the names
//! the phone syncs and the ones people chose for themselves are kept here, in a file next to the session.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use whatsapp_rust::{Client, Jid, Server};

use crate::protocol::Person;

/// The address Harness keeps for `jid`: the phone number's, when WhatsApp has told this device which number a hidden
/// ID belongs to.
pub async fn address(client: &Client, jid: &Jid) -> Jid {
    let jid = jid.to_non_ad();
    if jid.server == Server::Lid
        && let Ok(Some(entry)) = client.get_lid_pn_entry(&jid).await
        && !entry.phone_number.is_empty()
    {
        return Jid::pn(&*entry.phone_number);
    }
    jid
}

/// What a person is called until a name is known.
pub fn placeholder_name(jid: &Jid) -> String {
    if jid.server == Server::Pn { format!("+{}", jid.user) } else { "Unknown number".into() }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct KnownNames {
    /// As saved in the phone's address book.
    #[serde(default)]
    saved: String,
    /// The one they chose for themselves.
    #[serde(default)]
    chosen: String,
}

/// Everyone's names, by address.
pub struct Names {
    file: PathBuf,
    known: Mutex<HashMap<String, KnownNames>>,
}

impl Names {
    /// The names kept in `file`; none when it is missing or unreadable.
    pub fn open(file: PathBuf) -> Names {
        let known = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Names { file, known: Mutex::new(known) }
    }

    fn known(&self) -> MutexGuard<'_, HashMap<String, KnownNames>> {
        self.known.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn change(&self, address: &Jid, change: impl FnOnce(&mut KnownNames)) {
        let mut known = self.known();
        let names = known.entry(address.to_string()).or_default();
        let before = names.clone();
        change(names);
        if *names != before
            && let Err(e) = serde_json::to_vec(&*known).map_err(std::io::Error::from).and_then(|b| std::fs::write(&self.file, b))
        {
            log::warn!("could not keep the names: {e}");
        }
    }

    /// Keeps the name the phone's address book gives `address`.
    pub fn save(&self, address: &Jid, saved: &str) {
        self.change(address, |n| n.saved = saved.into());
    }

    /// `address`'s name: as saved on the phone, else the one they chose themselves (`chosen`, when the message at hand
    /// carries it), else their number. Keeps `chosen` for later.
    pub fn person(&self, address: &Jid, chosen: &str) -> Person {
        if !chosen.is_empty() {
            self.change(address, |n| n.chosen = chosen.into());
        }
        let known = self.known().get(&address.to_string()).cloned().unwrap_or_default();
        match [known.saved, known.chosen].into_iter().find(|n| !n.is_empty()) {
            Some(name) => Person { address: address.to_string(), name, placeholder: false },
            None => Person { address: address.to_string(), name: placeholder_name(address), placeholder: true },
        }
    }

    /// Everyone with a name.
    pub fn everyone(&self) -> Vec<Person> {
        let addresses: Vec<String> = self.known().keys().cloned().collect();
        addresses.iter().filter_map(|a| a.parse::<Jid>().ok()).map(|a| self.person(&a, "")).collect()
    }
}
