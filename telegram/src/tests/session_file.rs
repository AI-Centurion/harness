use grammers_session::types::{PeerAuth, PeerId, PeerInfo, UpdateState};
use grammers_session::Session;

use super::support::folder;
use crate::session_file::SessionFile;

#[tokio::test]
async fn the_session_is_kept_in_a_file_only_the_user_can_read_and_deleted_on_sign_out() {
    let file = folder("session").join("session.json");
    let session = SessionFile::open(file.clone()).unwrap();
    session.set_home_dc_id(4).await.unwrap();
    session.cache_peer(PeerInfo::User { id: 111, auth: Some(PeerAuth::from_hash(7)), bot: Some(false), is_self: None }).await.unwrap();
    session.set_update_state(UpdateState::Primary { pts: 10, date: 20, seq: 30 }).await.unwrap();
    session.set_update_state(UpdateState::Channel { id: 333, pts: 5 }).await.unwrap();
    session.set_update_state(UpdateState::Channel { id: 333, pts: 6 }).await.unwrap();
    session.set_update_state(UpdateState::Secondary { qts: 2 }).await.unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    let again = SessionFile::open(file.clone()).unwrap();
    assert_eq!(again.home_dc_id().unwrap(), 4);
    let reach = again.peer_ref(PeerId::user_unchecked(111)).await.unwrap().unwrap();
    assert_eq!(reach.auth.hash(), 7);
    let state = again.updates_state().await.unwrap();
    assert_eq!((state.pts, state.qts, state.date, state.seq), (10, 2, 20, 30));
    assert_eq!(state.channels.iter().map(|c| (c.id, c.pts)).collect::<Vec<_>>(), [(333, 6)]);
    assert!(again.dc_option(4).unwrap().is_some());

    again.remove().unwrap();
    assert!(!file.exists());
    again.remove().unwrap();
}

#[test]
fn an_unreadable_session_says_so() {
    let file = folder("unreadable-session").join("session.json");
    std::fs::write(&file, "not JSON").unwrap();
    assert!(SessionFile::open(file).err().unwrap().starts_with("The Telegram session is unreadable:"));
}
