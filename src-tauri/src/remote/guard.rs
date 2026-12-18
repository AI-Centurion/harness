//! The check every request passes first, and asking the Mac about a new device.

use super::*;

/// Runs before every request. A page on another name that resolves to this address (DNS rebinding) sends that name
/// as Host, and a page on another site sends its own Origin, so both are refused. Then `access::decide` gives the
/// request its access, from the listener, the token and, on the Tailscale address, who Tailscale says is calling.
/// Without access only `/pair`, which checks the token itself, the pairing page at `/`, and `PUBLIC` get through.
pub(super) async fn guard(State(s): State<Server>, mut req: Request, next: Next) -> Response {
    // A block, so no borrow of `req` is held across `next.run`, which would make the future not Send.
    {
        let header = |name| req.headers().get(name).map(|v| v.to_str().ok());
        if header(HOST) != Some(Some(s.host.as_str())) {
            return reply(
                StatusCode::FORBIDDEN,
                "Open the address shown under Pair phone in Harness on the Mac.",
            );
        }
        if header(ORIGIN).is_some_and(|o| o != Some(s.origin.as_str())) {
            return reply(
                StatusCode::FORBIDDEN,
                "Requests from other sites are refused.",
            );
        }
    }
    let switches = match with_db(&s.app.state::<Db>(), read) {
        Ok(v) => v,
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    // The server stops when both are switched off, but a connection opened before may still be kept alive.
    if !switches.listening() {
        return reply(
            StatusCode::SERVICE_UNAVAILABLE,
            "Phone access and sharing are switched off on the Mac.",
        );
    }
    let token = &switches.token;
    let sent = sent_token(req.headers())
        .filter(|_| switches.phone)
        .map(|t| same(t.as_bytes(), token.as_bytes()) && !token.is_empty());
    // Loopback never asks Tailscale: anything on this Mac can connect there and claim to be anyone.
    let (peer, owner) = match (
        s.listener,
        req.extensions().get::<ConnectInfo<SocketAddr>>(),
    ) {
        (Listener::Tailnet, Some(ConnectInfo(addr))) => (
            whois(addr.ip()).await,
            owner(&s.app).await.map(|o| o.device.login),
        ),
        _ => (None, None),
    };
    let decision = match with_db(&s.app.state::<Db>(), |c| {
        access::decide_with(
            c,
            s.listener,
            sent == Some(true),
            peer.as_ref(),
            owner.as_deref(),
        )
    }) {
        Ok(d) => unshared(d, switches.sharing),
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    if let (Decision::Ask, Some(p), Some(ConnectInfo(addr))) = (
        &decision,
        &peer,
        req.extensions().get::<ConnectInfo<SocketAddr>>(),
    ) {
        ask_mac(&s.app, p, &addr.ip().to_string());
    }
    let stranger = peer
        .as_ref()
        .is_some_and(|p| Some(&p.device.login) != owner.as_ref());
    let path = req.uri().path().to_string();
    match admit(
        &decision,
        req.method() == Method::GET,
        &path,
        sent,
        stranger,
    ) {
        Admit::Pass(access) => {
            // The page itself and /sw.js still load, so the phone can say so instead of "Can't connect".
            if access != Access::None
                && (path.starts_with("/call/") || path == "/terminal")
                && !setup_done(&s.app).await
            {
                return reply(StatusCode::LOCKED, SETTING_UP);
            }
            req.extensions_mut().insert(Who {
                access,
                peer,
                owner,
            });
            next.run(req).await
        }
        Admit::PairPage(note) => (
            [(CONTENT_TYPE, "text/html; charset=utf-8")],
            PAIR_PAGE.replace("{note}", note),
        )
            .into_response(),
        Admit::Refuse => reply(
            StatusCode::UNAUTHORIZED,
            "This phone is not paired, or its pairing token was replaced. Reload the page.",
        ),
    }
}

/// With sharing off only devices holding the token get in: the people invited, and the owner's devices that read, are
/// refused, and nobody is asked about.
pub(super) fn unshared(decision: Decision, sharing: bool) -> Decision {
    match decision {
        Decision::Grant(Access::Read | Access::Guest) | Decision::Ask if !sharing => {
            Decision::Refuse
        }
        d => d,
    }
}

/// Asks the Mac whether one of the owner's own devices, not paired with the token, may read: once per device, as a
/// notification, and in the window's New device dialog, which polls `device_requests`.
pub(super) fn ask_mac(app: &AppHandle, peer: &Peer, ip: &str) {
    if with_db(&app.state::<Db>(), |c| {
        shared::ask_access(c, &peer.device, ip)
    }) == Ok(true)
    {
        let body = format!(
            "{} wants to read your Harness. Allow or refuse it in Harness.",
            peer.device.name
        );
        crate::notify::send(
            app,
            "A new device wants read access",
            &body,
            serde_json::json!({}),
        );
    }
}
