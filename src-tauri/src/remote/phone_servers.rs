//! Opens a listed server on a phone. The phone's browser opens a page of the second worker (relay/server-pages), at an
//! address of its own, which opens a tunnel to this Mac like the phone page's and asks for the server's pages through
//! it. That page and the server's pages in it are untrusted: their tunnel reaches the one server the phone chose and
//! nothing else in Harness.
//!
//! The phone page asks for a link (`link`), which only a paired phone with Full access may. The link holds a ticket
//! that works once, within a minute. The browser that brings it is let in to that server, by the key it proves in the
//! handshake, until the phone opens another server or Harness restarts. Every request checks again that the phone
//! still has Full access and the server is still listed.

use super::*;
use crate::server_pages::Address;

mod grants;
mod page_stream;
mod request;
mod socket;
pub(super) use grants::{Grants, OpenServer};

/// What the browser is told when it may not open the server, or no longer.
const NOT_OPEN: &str = "Open the server again from Harness on this phone.";
const STOPPED: &str = "This server has stopped.";

/// The address that opens server `id` in the browser of the phone with key `phone`.
pub(crate) fn link(app: &AppHandle, id: i64, phone: &str) -> Result<String, String> {
    let opening = OpenServer { server: id, phone: phone.into() };
    address(app, &opening)?;
    let origin = own_relay::server_pages_origin(app).ok_or("Your relay on Cloudflare is still being updated to open servers on a phone. Try again in a minute.")?;
    let ticket = b64url(&random_bytes::<16>()?);
    app.state::<Remote>().phone_servers.issue(&ticket, opening, Instant::now());
    Ok(format!("{origin}/__harness/open#{ticket}.{}", keys(app)?.noise_public))
}

/// The server a browser with key `browser` is let in to, and the handshake's answer. `ticket` is empty when it comes back
/// after its tunnel closed.
pub(super) fn admit(app: &AppHandle, browser: &str, ticket: &str) -> Result<(serde_json::Value, OpenServer), String> {
    let grants = &app.state::<Remote>().phone_servers;
    let opening = grants.take(ticket, browser, Instant::now()).or_else(|| grants.of(browser)).ok_or(NOT_OPEN)?;
    let (server, address) = address(app, &opening)?;
    let answer = serde_json::json!({ "access": "server", "server": format!("{}/{}", server.project_id, server.name), "name": server.name, "path": path(&server.url), "host": address.authority() });
    Ok((answer, opening))
}

/// What comes after the origin in `url`: the page the server starts at.
fn path(url: &str) -> String {
    let after = |mark: char, part: Option<&str>| part.map_or(String::new(), |p| format!("{mark}{p}"));
    tauri::Url::parse(url).map_or("/".into(), |u| format!("{}{}{}", u.path(), after('?', u.query()), after('#', u.fragment())))
}

/// Server `opening` is for and where it is, while its phone has Full access and it is listed.
fn address(app: &AppHandle, opening: &OpenServer) -> Result<(db::Server, Address), String> {
    let (switches, device, server) = with_db(&app.state::<Db>(), |c| Ok((switches::read(c)?, shared::device(c, &opening.phone)?, db::server(c, opening.server)?)))?;
    if !switches.phone || access::decide(device.as_ref().map(|d| d.access.as_str()), false) != Decision::Grant(Access::Full) {
        return Err("Only a paired phone with Full access can open servers.".into());
    }
    let server = server.ok_or(STOPPED)?;
    let address = Address::of(&server).ok_or("This server is not on this Mac or on one of its GitHub runners.")?;
    Ok((server, address))
}

/// Starts the request that opens `stream`, from browser `browser`: a page's request or a WebSocket. Gives the sender for
/// what the browser sends on it next.
pub(super) fn start(app: &AppHandle, opening: &OpenServer, browser: &str, stream: u32, msg: Msg, replies: mpsc::UnboundedSender<Reply>) -> Option<mpsc::UnboundedSender<Msg>> {
    let refuse = |status, why: &str| {
        let _ = replies.send(Reply { stream, msg: failed(status, why), end: true });
        None
    };
    let op = msg.header["op"].as_str().unwrap_or_default().to_string();
    if op == "ping" {
        let _ = replies.send(Reply { stream, msg: answered(StatusCode::OK, serde_json::json!({}), []), end: true });
        return None;
    }
    if op != "request" && op != "socket" {
        return refuse(StatusCode::FORBIDDEN, "A server's page can reach its own server only.");
    }
    // Another server opened on the phone since takes this one's place.
    if app.state::<Remote>().phone_servers.of(browser).as_ref() != Some(opening) {
        return refuse(StatusCode::FORBIDDEN, NOT_OPEN);
    }
    let address = match address(app, opening) {
        Ok((_, address)) => address,
        Err(e) => return refuse(StatusCode::FORBIDDEN, &e),
    };
    let (input, inputs) = mpsc::unbounded_channel();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if op == "request" {
            request::carry(app, address, stream, msg, inputs, replies).await;
        } else {
            socket::carry(app, address, stream, msg, inputs, replies).await;
        }
    });
    Some(input)
}

#[cfg(test)]
mod tests;
