//! Listens on loopback for the pages of the servers on GitHub runners, all at one port. The host name says which server
//! a request is for; a request for any other name, plain `localhost` among them, is refused.

use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::sync::Mutex;

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Router;

use super::*;

/// The key in the `settings` table of the port used last, so a server's address stays the same.
const PORT: &str = "runner_servers_port";

/// The port in use, once a runner has listed a server.
#[derive(Default)]
pub(crate) struct Listener(Mutex<Option<u16>>);

/// The port this Mac serves runners' servers at. Starts listening the first time.
pub(crate) fn port(app: &AppHandle) -> Result<u16, String> {
    let listener = app.state::<Listener>();
    let mut port = listener.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(port) = *port {
        return Ok(port);
    }
    let db = app.state::<Db>();
    let last = with_db(&db, |c| db::get_setting(c, PORT))?.and_then(|p| p.parse().ok()).unwrap_or(0);
    let (at, sockets) = listen(last).or_else(|_| listen(0)).map_err(|e| format!("Harness could not listen for runners' servers: {e}"))?;
    with_db(&db, |c| db::set_setting(c, PORT, &at.to_string()))?;
    for socket in sockets {
        tauri::async_runtime::spawn(serve(app.clone(), socket, at));
    }
    Ok(*port.insert(at))
}

/// Sockets on both loopback addresses, as a browser may try either for `<server>.localhost`; port 0 is any free one.
fn listen(port: u16) -> std::io::Result<(u16, Vec<TcpListener>)> {
    let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let port = v4.local_addr()?.port();
    let v6 = TcpListener::bind((Ipv6Addr::LOCALHOST, port))?;
    v4.set_nonblocking(true)?;
    v6.set_nonblocking(true)?;
    Ok((port, vec![v4, v6]))
}

async fn serve(app: AppHandle, socket: TcpListener, port: u16) {
    let Ok(socket) = tokio::net::TcpListener::from_std(socket) else { return };
    let _ = axum::serve(socket, Router::new().fallback(pass_on).with_state((app, port))).await;
}

/// The server's part of host `<server>.localhost:<port>`; None for any other host.
pub(super) fn server_part(host: &str, port: u16) -> Option<&str> {
    let part = host.strip_suffix(&format!(":{port}"))?.strip_suffix(".localhost")?;
    (!part.is_empty() && !part.contains('.')).then_some(part)
}

async fn pass_on(State((app, port)): State<(AppHandle, u16)>, request: Request) -> Response {
    let host = request.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default().to_lowercase();
    let Some(name) = server_part(&host, port) else {
        return (StatusCode::FORBIDDEN, "Open the server from its project's row in Harness.").into_response();
    };
    let found = with_db(&app.state::<Db>(), |c| db::server_with_host_name(c, name)).ok().flatten();
    let Some(address) = found.as_ref().and_then(Address::of) else {
        return (StatusCode::NOT_FOUND, "Harness lists no server with this name.").into_response();
    };
    let answered = async { exchange(address.connect(&app).await?, &address, &format!("http://{host}"), request).await };
    match answered.await {
        Ok(answer) => answer,
        Err(e) => (StatusCode::BAD_GATEWAY, format!("The server on the GitHub runner did not answer: {e}")).into_response(),
    }
}
