//! The Telegram session: the keys this sign-in holds, the people and chats it can address, and how far it has read
//! Telegram's updates. Kept as JSON in a file only the user can read, rewritten on each change, so no C library is
//! built for it.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use grammers_session::types::{ChannelState, DcOption, PeerId, PeerInfo, UpdateState, UpdatesState};
use grammers_session::{BoxFuture, Session, SessionData};
use serde::{Deserialize, Serialize};

/// What the file holds.
#[derive(Serialize, Deserialize)]
struct Saved {
    home_dc: i32,
    dc_options: Vec<DcOption>,
    peers: Vec<PeerInfo>,
    updates_state: UpdatesState,
}

struct Kept {
    home_dc: i32,
    dc_options: HashMap<i32, DcOption>,
    peers: HashMap<PeerId, PeerInfo>,
    updates_state: UpdatesState,
}

pub struct SessionFile {
    file: PathBuf,
    kept: Mutex<Kept>,
}

impl SessionFile {
    /// The session in `file`, or a new one when there is none.
    pub fn open(file: PathBuf) -> Result<SessionFile, String> {
        let kept = match std::fs::read(&file) {
            Ok(bytes) => {
                let saved: Saved = serde_json::from_slice(&bytes).map_err(|e| format!("The Telegram session is unreadable: {e}"))?;
                Kept {
                    home_dc: saved.home_dc,
                    dc_options: saved.dc_options.into_iter().map(|o| (o.id, o)).collect(),
                    peers: saved.peers.into_iter().map(|p| (p.id(), p)).collect(),
                    updates_state: saved.updates_state,
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let new = SessionData::default();
                Kept { home_dc: new.home_dc, dc_options: new.dc_options, peers: new.peer_infos, updates_state: new.updates_state }
            }
            Err(e) => return Err(format!("Could not read the Telegram session: {e}")),
        };
        Ok(SessionFile { file, kept: Mutex::new(kept) })
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Changes what is kept, then rewrites the file.
    fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<(), std::io::Error> {
        let mut kept = self.kept();
        change(&mut kept);
        let saved = Saved {
            home_dc: kept.home_dc,
            dc_options: kept.dc_options.values().cloned().collect(),
            peers: kept.peers.values().cloned().collect(),
            updates_state: kept.updates_state.clone(),
        };
        write_private(&self.file, &serde_json::to_vec(&saved)?)
    }

    /// Deletes the file, as when signing out.
    pub fn remove(&self) -> Result<(), String> {
        match std::fs::remove_file(&self.file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not delete the Telegram session: {e}")),
            _ => Ok(()),
        }
    }
}

/// Writes `bytes` to `file` through a file beside it that only the user can read, so a half-written session never
/// takes its place.
pub fn write_private(file: &Path, bytes: &[u8]) -> Result<(), std::io::Error> {
    let partial = file.with_extension("part");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut written = options.open(&partial)?;
    written.write_all(bytes)?;
    written.sync_all()?;
    std::fs::rename(&partial, file)
}

impl Session for SessionFile {
    type Error = std::io::Error;

    fn home_dc_id(&self) -> Result<i32, Self::Error> {
        Ok(self.kept().home_dc)
    }

    fn set_home_dc_id(&self, dc_id: i32) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { self.change(|k| k.home_dc = dc_id) })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, Self::Error> {
        Ok(self.kept().dc_options.get(&dc_id).cloned())
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> BoxFuture<'_, Result<(), Self::Error>> {
        let dc_option = dc_option.clone();
        Box::pin(async move { self.change(|k| {
                k.dc_options.insert(dc_option.id, dc_option);
            }) })
    }

    fn peer(&self, peer: PeerId) -> BoxFuture<'_, Result<Option<PeerInfo>, Self::Error>> {
        Box::pin(async move { Ok(self.kept().peers.get(&peer).cloned()) })
    }

    fn cache_peer(&self, peer: PeerInfo) -> BoxFuture<'_, Result<(), Self::Error>> {
        self.cache_peers(vec![peer])
    }

    fn cache_peers(&self, peers: Vec<PeerInfo>) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            self.change(|k| {
                for peer in peers {
                    k.peers.entry(peer.id()).or_insert_with(|| peer.clone()).extend_info(&peer);
                }
            })
        })
    }

    fn updates_state(&self) -> BoxFuture<'_, Result<UpdatesState, Self::Error>> {
        Box::pin(async move { Ok(self.kept().updates_state.clone()) })
    }

    fn set_update_state(&self, update: UpdateState) -> BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move { self.change(|k| apply(&mut k.updates_state, update)) })
    }
}

fn apply(state: &mut UpdatesState, update: UpdateState) {
    match update {
        UpdateState::All(all) => *state = all,
        UpdateState::Primary { pts, date, seq } => (state.pts, state.date, state.seq) = (pts, date, seq),
        UpdateState::Secondary { qts } => state.qts = qts,
        UpdateState::Channel { id, pts } => {
            state.channels.retain(|c| c.id != id);
            state.channels.push(ChannelState { id, pts });
        }
    }
}
