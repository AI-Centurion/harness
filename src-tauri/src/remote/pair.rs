//! Pairing a phone with the token.

use super::*;

/// Checks the token typed on the pairing page and keeps it in a cookie, which the browser then sends with every
/// request, the WebSocket included, so the token never goes in an address. HttpOnly keeps it from page scripts,
/// Secure on the HTTPS address from plain HTTP. Max-Age is the most browsers allow.
///
/// SameSite=Lax, not Strict: Chrome on Android treats opening the installed app from the home screen as arriving
/// from another app, and sends no Strict cookie with that first page load, so the phone would be asked to pair
/// again. Lax cookies also go with that load, but still not with requests other sites' pages make here (fetches,
/// form posts, frames, WebSockets); a link from another site can only open the app in the paired phone's own tab.
///
/// An empty body takes the token from the cookie instead: the pairing page sends one when it loads, since a cookie
/// held back from the page load still goes with the page's own requests. That pairs a phone whose cookie was set
/// before it was Lax without asking for the token, and gives it the cookie as it is now.
pub(super) async fn pair(
    State(s): State<Server>,
    Extension(who): Extension<Who>,
    headers: HeaderMap,
    body: String,
) -> Response {
    let token = match with_db(&s.app.state::<Db>(), read) {
        Ok(Switches {
            phone: true, token, ..
        }) => token,
        Ok(_) => {
            return reply(
                StatusCode::SERVICE_UNAVAILABLE,
                "Phone access is switched off on the Mac.",
            )
        }
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    let typed = match body.trim() {
        "" => sent_token(&headers).unwrap_or_default(),
        t => t,
    };
    if token.is_empty() || !same(typed.as_bytes(), token.as_bytes()) {
        return reply(StatusCode::UNAUTHORIZED, "The Mac refused this token.");
    }
    if !setup_done(&s.app).await {
        return reply(StatusCode::LOCKED, SETTING_UP);
    }
    if s.listener == Listener::Tailnet {
        if let Err((status, e)) = pin(&s.app, &who) {
            return reply(status, &e);
        }
    }
    let secure = if s.origin.starts_with("https:") {
        "; Secure"
    } else {
        ""
    };
    let cookie =
        format!("{COOKIE_NAME}={typed}; Path=/; HttpOnly; SameSite=Lax; Max-Age=34560000{secure}");
    (StatusCode::NO_CONTENT, [(SET_COOKIE, cookie)]).into_response()
}

/// On the Tailscale address the token pairs only the owner's own devices, and the device is recorded: from then on it
/// gets full access there with the token (see `access::decide`).
pub(super) fn pin(app: &AppHandle, who: &Who) -> Result<(), (StatusCode, String)> {
    let peer = pairable(who).map_err(|e| (StatusCode::FORBIDDEN, e.to_string()))?;
    with_db(&app.state::<Db>(), |c| shared::pin_device(c, &peer.device))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// The device to pair: the caller's, if signed in to Tailscale as the owner.
pub(super) fn pairable(who: &Who) -> Result<&Peer, &'static str> {
    who.peer
        .as_ref()
        .filter(|p| Some(&p.device.login) == who.owner.as_ref())
        .ok_or("Only devices signed in to Tailscale as the Mac's owner can pair. Ask the owner to invite you to read.")
}
