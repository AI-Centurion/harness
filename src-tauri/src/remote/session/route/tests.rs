use std::time::Duration;

use super::*;

fn direct() -> (
    Direct,
    mpsc::UnboundedReceiver<Vec<u8>>,
    mpsc::UnboundedSender<Vec<u8>>,
    oneshot::Sender<()>,
) {
    let (to_session, inbound) = mpsc::unbounded_channel();
    let (outbound, from_session) = mpsc::unbounded_channel();
    let (open_tx, open) = oneshot::channel();
    (
        Direct {
            inbound,
            outbound,
            open,
        },
        from_session,
        to_session,
        open_tx,
    )
}

#[test]
fn answers_one_offer_a_tunnel() {
    let mut route = Route::default();
    assert!(route.free());
    route.answering();
    assert!(!route.free());
    route.set(direct().0);
    assert!(!route.free());
}

#[test]
fn a_page_cannot_move_to_a_channel_there_is_not() {
    assert!(!Route::default().page_moved());
    let mut route = Route::default();
    route.set(direct().0);
    assert!(route.page_moved());
}

#[test]
fn the_tunnel_outlives_a_channel_only_if_neither_side_moved() {
    let lose = |reading, sending| {
        let mut route = Route::default();
        route.set(direct().0);
        (route.reading, route.sending) = (reading, sending);
        let survives = route.lost();
        assert!(route.free(), "a lost channel is forgotten");
        survives
    };
    assert!(lose(false, false));
    assert!(!lose(true, false));
    assert!(!lose(false, true));
}

#[test]
fn reads_the_channel_only_once_the_page_moved() {
    tauri::async_runtime::block_on(async {
        let (d, _from_session, to_session, _open) = direct();
        let mut route = Route::default();
        route.set(d);
        to_session.send(b"early".to_vec()).unwrap();
        let waited = tokio::time::timeout(
            Duration::from_millis(20),
            next_direct(&mut route.inbound, route.reading),
        )
        .await;
        assert!(
            waited.is_err(),
            "a frame on the channel waits until the page moved"
        );
        assert!(route.page_moved());
        assert_eq!(
            next_direct(&mut route.inbound, route.reading).await,
            Some(b"early".to_vec())
        );
    });
}

#[test]
fn settles_whether_the_channel_opened() {
    tauri::async_runtime::block_on(async {
        let (d, _from_session, _to_session, open_tx) = direct();
        let mut route = Route::default();
        route.set(d);
        open_tx.send(()).unwrap();
        assert!(opened(&mut route.open).await);
        assert!(route.open.is_none());

        let (d, ..) = direct();
        route.set(d);
        assert!(
            !opened(&mut route.open).await,
            "the peer ended before its channel opened"
        );
    });
}

#[test]
fn sends_on_the_channel_until_it_is_gone() {
    let (d, from_session, ..) = direct();
    let mut route = Route::default();
    assert!(!route.send_direct(vec![1]));
    route.set(d);
    assert!(route.send_direct(vec![1]));
    drop(from_session);
    assert!(!route.send_direct(vec![2]));
}
