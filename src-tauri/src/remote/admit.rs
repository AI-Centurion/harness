//! What `guard` decides from a request's token and who Tailscale says is calling.

use super::*;

pub(super) fn reply(status: StatusCode, message: &str) -> Response {
    (
        status,
        [(CONTENT_TYPE, "application/json")],
        serde_json::Value::from(message).to_string(),
    )
        .into_response()
}

/// Constant time for equal lengths; the length is not secret.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

pub(super) fn sent_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE_NAME)?.strip_prefix('='))
}

/// What `guard` found out about a request, for the handlers behind it.
#[derive(Clone)]
pub(super) struct Who {
    pub(super) access: Access,
    /// Who Tailscale says is calling, on the Tailscale address.
    pub(super) peer: Option<Peer>,
    /// The login signed in to Tailscale on this Mac, on the Tailscale address.
    pub(super) owner: Option<String>,
}

/// What `guard` does with a request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Admit {
    /// On to its route, with this access.
    Pass(Access),
    /// The pairing page, with a note.
    PairPage(&'static str),
    Refuse,
}

/// `/pair` and `PUBLIC` pass with no access: `pair` checks the token itself. `stranger`: Tailscale names someone
/// who is not the owner.
pub(super) fn admit(
    decision: &Decision,
    get: bool,
    path: &str,
    sent: Option<bool>,
    stranger: bool,
) -> Admit {
    if let Decision::Grant(access) = decision {
        return Admit::Pass(*access);
    }
    if path == "/pair" || (get && PUBLIC.contains(&path)) {
        return Admit::Pass(Access::None);
    }
    if !(get && path == "/") {
        return Admit::Refuse;
    }
    Admit::PairPage(match decision {
        Decision::Ask => ASKING_NOTE,
        Decision::Pair => "",
        _ if stranger => NOT_INVITED_NOTE,
        _ if sent.is_some() => REFUSED_NOTE,
        _ => "",
    })
}

/// How long an answer from `tailscale whois` is kept.
pub(super) const WHOIS_FOR: Duration = Duration::from_secs(60);

/// Who Tailscale says is at `ip`, kept for `WHOIS_FOR`. None when nobody is signed in there, or Tailscale did not
/// answer (not kept, so the next request asks again).
pub(super) async fn whois(ip: IpAddr) -> Option<Peer> {
    static KNOWN: LazyLock<Mutex<HashMap<IpAddr, (Instant, Option<Peer>)>>> =
        LazyLock::new(Default::default);
    if let Some((at, peer)) = KNOWN.lock().ok()?.get(&ip) {
        if at.elapsed() < WHOIS_FOR {
            return peer.clone();
        }
    }
    let out = tauri::async_runtime::spawn_blocking(move || {
        tailscale(&["whois", "--json", &ip.to_string()])
    })
    .await
    .ok()?
    .ok()?;
    let peer = access::parse_whois(&out);
    KNOWN
        .lock()
        .ok()?
        .insert(ip, (Instant::now(), peer.clone()));
    peer
}

/// The person signed in to Tailscale on this Mac, and this Mac as a tailnet device. None while the server is not
/// listening on the Tailscale address.
pub async fn owner(app: &AppHandle) -> Option<Peer> {
    let ip = app.state::<Remote>().server.lock().ok()?.ip?;
    whois(ip.into()).await
}
