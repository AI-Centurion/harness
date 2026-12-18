//! The HTTP server, and the check that the Mac's setup is done.

use super::*;

#[derive(Clone)]
pub(super) struct Server {
    pub(super) app: AppHandle,
    pub(super) listener: Listener,
    /// `ip:port` or `name:port`, the only Host a request may name.
    pub(super) host: String,
    /// The only Origin a request may name: the scheme and `host`.
    pub(super) origin: String,
}

pub(super) async fn serve(
    app: AppHandle,
    on: Listener,
    host: String,
    origin: String,
    listener: std::net::TcpListener,
) {
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
        return;
    };
    let state = Server {
        app,
        listener: on,
        host,
        origin,
    };
    let router = Router::new()
        .route("/pair", post(pair))
        // Before `/call/{cmd}` in effect: axum prefers the fixed path.
        .route(
            "/call/save_attachment",
            post(attach).layer(DefaultBodyLimit::max(crate::attachments::MAX)),
        )
        .route("/call/{cmd}", post(call))
        .route("/terminal", get(terminal))
        .fallback(page)
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state);
    let _ = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await;
}

/// The one answer to a phone while the Mac's first-start setup is not finished; src/transport.ts knows it by its status.
pub(super) const SETTING_UP: &str =
    "Harness on the Mac is still being set up. Try again once that is done.";

/// Whether the Mac's setup is finished. Until it is, this runs the Mac window's own check, one at a time and at most
/// every 2 seconds, so the answer does not depend on the window polling (it stops when hidden to the tray or before
/// it first loads). A request that arrives during a check waits for it, so only a check that found something missing
/// refuses the phone; the phone page sends several requests at once as it loads.
pub(super) async fn setup_done(app: &AppHandle) -> bool {
    // When the last check finished.
    static LAST: tokio::sync::Mutex<Option<Instant>> = tokio::sync::Mutex::const_new(None);
    if crate::setup::done() {
        return true;
    }
    let mut last = LAST.lock().await;
    // Found by the check this request waited for, or by the Mac window's.
    if crate::setup::done() {
        return true;
    }
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
        return false;
    }
    let _ = crate::commands::terminals::setup_check(app.state::<Db>()).await;
    *last = Some(Instant::now());
    crate::setup::done()
}
