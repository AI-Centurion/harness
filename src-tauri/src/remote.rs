//! Lets a phone use the app over Tailscale, and the people the owner invites read it: an HTTP server on this Mac's
//! Tailscale address serves the built UI, runs the window's own commands by name, and streams terminals over
//! WebSockets. It listens while phone access (the Pair phone dialog) or sharing (Settings, on unless switched off) is
//! on; the pairing token counts only while phone access is on, and invited people get in only while sharing is.
//!
//! Anyone holding the pairing token can type into terminals here, so every request is checked in `guard`.
//!
//! The same server also answers on 127.0.0.1, behind `tailscale serve`, which gives it an HTTPS address on this Mac's
//! tailnet name: a phone's browser installs a web app only from HTTPS. Tailscale holds and renews the certificate.
//! The Tailscale app on macOS proxies only to loopback, not to the Tailscale address or a Unix socket, hence the
//! loopback listener. Any process on this Mac can reach it and can send any Host and Origin, so for it those checks
//! only stop web pages (DNS rebinding, other sites); the token is what keeps other processes out.
//!
//! On the Tailscale address, Tailscale names the person and device behind each connection (`tailscale whois`), so
//! the owner can invite other people on the tailnet to read: see access.rs for who gets what.

use std::collections::HashMap;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::rejection::BytesRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, Query, Request, State};
use axum::http::header::{CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use rusqlite::Connection;
use tauri::async_runtime::JoinHandle;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Manager};
use tokio::sync::watch;

use crate::access::{self, Access, Caller, Decision, Listener, Peer, Verdict};
use crate::db::shared;
use crate::terminal::Terminals;
use crate::{db, with_db, Db};

pub const PORT: u16 = 47615;
/// The port of the HTTPS address on the tailnet name: not 443, which the user may serve something else on.
const HTTPS_PORT: u16 = 47616;
/// What `tailscale serve` proxies the HTTPS address to.
const BACKEND: &str = "http://127.0.0.1:47615";
/// Where the Tailscale app keeps its command-line tool, for when `tailscale` is not on the PATH.
const TAILSCALE_APP: &str = "/Applications/Tailscale.app/Contents/MacOS/Tailscale";
/// Served without the token: Chrome fetches the web app manifest, and the icons it and notifications name, without cookies.
const PUBLIC: &[&str] = &["/manifest.json", "/icon-192.png", "/icon-512.png", "/icon-maskable.png", "/badge-96.png"];
/// How often the Tailscale address is looked up again, so the server follows Tailscale starting, stopping or
/// changing address. The Pair phone dialog also looks it up when it opens and every few seconds while open.
const RECHECK: Duration = Duration::from_secs(10);
/// Keys in the `settings` table.
pub const ON: &str = "remote_access";
/// Sharing with the people invited: on unless saved as "false".
pub const SHARING: &str = "tailnet_sharing";
pub const TOKEN: &str = "remote_token";
const COOKIE_NAME: &str = "harness_token";

pub struct Remote {
    server: Mutex<Running>,
    /// Bumped to close every open terminal socket: on a new token, and when the server stops.
    epoch: watch::Sender<()>,
}

impl Default for Remote {
    fn default() -> Self {
        Remote { server: Mutex::default(), epoch: watch::channel(()).0 }
    }
}

#[derive(Default)]
struct Running {
    /// The address the server listens on; None when it is not running.
    ip: Option<Ipv4Addr>,
    /// Phone access as last applied, so switching it off closes the paired phones' terminals.
    phone: bool,
    task: Option<JoinHandle<()>>,
    error: Option<String>,
    /// This Mac's tailnet name while the HTTPS address is set up, and the loopback server behind it.
    https: Option<(String, JoinHandle<()>)>,
    /// Why there is no HTTPS address.
    https_error: Option<String>,
}

impl Remote {
    pub fn cut_off(&self) {
        self.epoch.send_replace(());
    }
}

/// What the Pair phone dialog shows.
#[derive(serde::Serialize)]
pub struct Status {
    /// Phone access.
    on: bool,
    /// The address to open on the phone; None while the server is not running.
    url: Option<String>,
    /// The HTTPS address, from which the phone can install the app; None when it could not be set up.
    https_url: Option<String>,
    https_error: Option<String>,
    token: String,
    error: Option<String>,
}

/// The saved switches and the pairing token.
struct Switches {
    phone: bool,
    sharing: bool,
    token: String,
}

impl Switches {
    /// Whether the server listens on the Tailscale address.
    fn listening(&self) -> bool {
        self.phone || self.sharing
    }
}

fn read(c: &Connection) -> Result<Switches, String> {
    Ok(Switches { phone: db::get_setting(c, ON)?.as_deref() == Some("true"), sharing: sharing_on(c)?, token: db::get_setting(c, TOKEN)?.unwrap_or_default() })
}

/// Sharing with the people invited: on unless switched off in Settings.
pub fn sharing_on(c: &Connection) -> Result<bool, String> {
    Ok(db::get_setting(c, SHARING)?.as_deref() != Some("false"))
}

/// Phone access is switched on but the server is not listening, so the phone cannot connect (the status orb).
pub fn phone_cut_off(app: &AppHandle) -> bool {
    with_db(&app.state::<Db>(), read).is_ok_and(|s| s.phone) && app.state::<Remote>().server.lock().is_ok_and(|s| s.ip.is_none())
}

/// 128 bits from the OS random source, as hex.
// The token is the phone server's only access control: never make it shorter.
pub fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes)).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Starts, stops or moves the server to match the setting and the Tailscale address, and returns the result.
pub fn refresh(app: &AppHandle) -> Result<Status, String> {
    let switches = with_db(&app.state::<Db>(), read)?;
    let remote = app.state::<Remote>();
    let mut server = remote.server.lock().map_err(|e| e.to_string())?;
    let (ip, ip_error) = match if switches.listening() { tailscale_ip(server.ip) } else { Ok(None) } {
        Ok(ip) => (ip, None),
        Err(e) => (None, Some(e)),
    };
    let restarted = server.ip != ip;
    if restarted {
        if let Some(task) = server.task.take() {
            task.abort();
        }
        stop_https(&mut server);
        remote.cut_off();
        server.ip = None;
        server.error = None;
        server.https_error = None;
        if let Some(ip) = ip {
            let host = format!("{ip}:{PORT}");
            match listen((ip, PORT)) {
                Ok(listener) => {
                    let origin = format!("http://{host}");
                    server.task = Some(tauri::async_runtime::spawn(serve(app.clone(), Listener::Tailnet, host.clone(), origin, listener)));
                    server.ip = Some(ip);
                }
                // `ip` stays None, so the next refresh tries again.
                Err(e) => server.error = Some(format!("Could not listen on {host}: {e}")),
            }
        }
    }
    if ip.is_none() {
        server.error = ip_error;
    }
    apply_phone(app, &remote, &mut server, switches.phone, restarted);
    Ok(Status {
        on: switches.phone,
        url: server.ip.map(|ip| format!("http://{ip}:{PORT}/")),
        https_url: server.https.as_ref().map(|(name, _)| format!("https://{name}:{HTTPS_PORT}/")),
        https_error: server.https_error.clone(),
        token: if switches.phone { switches.token } else { String::new() },
        error: server.error.clone(),
    })
}

/// Sets up the HTTPS address, which only a phone uses, as the server starts or phone access is switched on, and takes
/// it down and closes the phones' terminals as phone access is switched off.
fn apply_phone(app: &AppHandle, remote: &Remote, server: &mut Running, phone: bool, restarted: bool) {
    match https_step(phone, server.phone, restarted, server.ip.is_some(), server.https.is_some()) {
        HttpsStep::Start => match start_https(app) {
            Ok(https) => server.https = Some(https),
            Err(e) => server.https_error = Some(e),
        },
        HttpsStep::Stop => {
            stop_https(server);
            server.https_error = None;
            remote.cut_off();
        }
        HttpsStep::Keep => {}
    }
    server.phone = phone;
}

#[derive(Debug, PartialEq, Eq)]
enum HttpsStep {
    Start,
    Stop,
    Keep,
}

/// What `apply_phone` does. `was`: phone access as last applied.
// shortcut: started only as the server starts or phone access goes on; a fix made in Tailscale needs phone access
// switched off and on, as the message says. Retry on each refresh if that proves a nuisance.
fn https_step(phone: bool, was: bool, restarted: bool, listening: bool, https: bool) -> HttpsStep {
    match (phone, was) {
        (true, _) if listening && !https && (restarted || !was) => HttpsStep::Start,
        (false, true) => HttpsStep::Stop,
        _ => HttpsStep::Keep,
    }
}

/// Takes the HTTPS address down as the app quits. After a crash it stays in Tailscale, pointing at nothing (a phone
/// gets an error page from Tailscale), until Harness next runs with phone access on and takes it back.
pub fn stop(app: &AppHandle) {
    if let Ok(mut server) = app.state::<Remote>().server.lock() {
        stop_https(&mut server);
    }
}

fn listen(addr: (Ipv4Addr, u16)) -> std::io::Result<std::net::TcpListener> {
    std::net::TcpListener::bind(addr).and_then(|l| l.set_nonblocking(true).map(|()| l))
}

/// Runs the Tailscale command-line tool: from the PATH, else from the Tailscale app.
pub(crate) fn tailscale(args: &[&str]) -> Result<String, String> {
    // The Tailscale app's binary starts its GUI instead of answering unless it sees a terminal variable, and an app
    // started by macOS has none.
    let run = |program| {
        std::process::Command::new(program).args(args).env("TERM", "dumb").stdin(std::process::Stdio::null()).output()
    };
    let out = match run("tailscale") {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => run(TAILSCALE_APP),
        r => r,
    }
    .map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            "Harness cannot find Tailscale's command-line tool: `tailscale` is not on the PATH and Tailscale is not in \
             the Applications folder."
                .to_string()
        }
        _ => format!("Could not run Tailscale's command-line tool: {e}"),
    })?;
    if !out.status.success() {
        return Err(format!("Tailscale answered: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Whether the HTTPS port of `name` is set up in `tailscale serve`: None when free, Some(true) when as Harness sets
/// it up, Some(false) when the user has put something else there.
fn serve_entry(name: &str) -> Result<Option<bool>, String> {
    let status: serde_json::Value = serde_json::from_str(&tailscale(&["serve", "status", "--json"])?).map_err(|e| e.to_string())?;
    if status["TCP"][HTTPS_PORT.to_string()].is_null() {
        return Ok(None);
    }
    let handlers = &status["Web"][format!("{name}:{HTTPS_PORT}")]["Handlers"];
    Ok(Some(handlers.as_object().is_some_and(|h| h.len() == 1) && handlers["/"]["Proxy"] == BACKEND))
}

/// Gives the server an HTTPS address on this Mac's tailnet name, through `tailscale serve` (tailnet only, never
/// funnel). `--bg` keeps it in Tailscale's settings until `stop_https` removes it; only Harness's own entry is
/// added or removed. Returns the name and the loopback server.
fn start_https(app: &AppHandle) -> Result<(String, JoinHandle<()>), String> {
    let status: serde_json::Value = serde_json::from_str(&tailscale(&["status", "--json"])?).map_err(|e| e.to_string())?;
    let name = status["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.').to_string();
    let certs = status["CertDomains"].as_array().is_some_and(|d| d.iter().any(|d| d == name.as_str()));
    if name.is_empty() || !certs {
        return Err("Turn on MagicDNS and HTTPS certificates in the DNS page of the Tailscale admin console, then \
                    switch phone access off and on here."
            .to_string());
    }
    // Before `serve`, so a failure here leaves nothing behind in Tailscale.
    let listener = listen((Ipv4Addr::LOCALHOST, PORT)).map_err(|e| format!("Could not listen on 127.0.0.1:{PORT}: {e}"))?;
    let port = HTTPS_PORT.to_string();
    match serve_entry(&name)? {
        Some(false) => {
            return Err(format!(
                "Port {port} of {name} is already used by another `tailscale serve` setting. Remove it, then switch \
                 phone access off and on here."
            ))
        }
        Some(true) => {}
        None => drop(tailscale(&["serve", "--bg", "--yes", &format!("--https={port}"), BACKEND])?),
    }
    let host = format!("{name}:{port}");
    let task = tauri::async_runtime::spawn(serve(app.clone(), Listener::Loopback, host.clone(), format!("https://{host}"), listener));
    Ok((name, task))
}

fn stop_https(server: &mut Running) {
    let Some((name, task)) = server.https.take() else { return };
    task.abort();
    if serve_entry(&name) == Ok(Some(true)) {
        let _ = tailscale(&["serve", &format!("--https={HTTPS_PORT}"), "off"]);
    }
}

/// Calls `refresh` every `RECHECK` for as long as the app runs. While phone access is off that is one database read.
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        let _ = refresh(&app);
        std::thread::sleep(RECHECK);
    });
}

/// This Mac's Tailscale address. None when Tailscale is not up; an error when it cannot be confirmed.
/// Other VPNs (NetBird, for one) also put 100.64.0.0/10 addresses on `utun` interfaces, so a candidate found there
/// is bound only once Tailscale's command-line tool names it. `confirmed`, the address already listened on, is
/// kept without asking again, since the tool takes about a second and this runs every `RECHECK`.
fn tailscale_ip(confirmed: Option<Ipv4Addr>) -> Result<Option<Ipv4Addr>, String> {
    let candidates = utun_cgnat_ips();
    if candidates.is_empty() {
        return Ok(None);
    }
    if confirmed.is_some_and(|ip| candidates.contains(&ip)) {
        return Ok(confirmed);
    }
    let out = tailscale(&["ip", "-4"]).map_err(|e| format!("Harness is not listening for the phone: it could not confirm this Mac's Tailscale address. {e}"))?;
    let ip: Ipv4Addr = out.trim().parse().map_err(|_| format!("Tailscale's command-line tool gave no IPv4 address: {}", out.trim()))?;
    // Not on an interface: Tailscale is stopped and the candidates belong to another VPN.
    Ok(candidates.contains(&ip).then_some(ip))
}

/// The IPv4 addresses in 100.64.0.0/10 on `utun` interfaces.
fn utun_cgnat_ips() -> Vec<Ipv4Addr> {
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list`, which is only read here and freed once, after the last read.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut p = list;
        while let Some(ifa) = p.as_ref() {
            p = ifa.ifa_next;
            if ifa.ifa_addr.is_null()
                || i32::from((*ifa.ifa_addr).sa_family) != libc::AF_INET
                || !std::ffi::CStr::from_ptr(ifa.ifa_name).to_bytes().starts_with(b"utun")
            {
                continue;
            }
            let ip = Ipv4Addr::from(u32::from_be((*(ifa.ifa_addr as *const libc::sockaddr_in)).sin_addr.s_addr));
            let [a, b, ..] = ip.octets();
            if a == 100 && b & 0xc0 == 64 {
                found.push(ip);
            }
        }
        libc::freeifaddrs(list);
        found
    }
}

#[derive(Clone)]
struct Server {
    app: AppHandle,
    listener: Listener,
    /// `ip:port` or `name:port`, the only Host a request may name.
    host: String,
    /// The only Origin a request may name: the scheme and `host`.
    origin: String,
}

async fn serve(app: AppHandle, on: Listener, host: String, origin: String, listener: std::net::TcpListener) {
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
    let state = Server { app, listener: on, host, origin };
    let router = Router::new()
        .route("/pair", post(pair))
        // Before `/call/{cmd}` in effect: axum prefers the fixed path.
        .route("/call/save_attachment", post(attach).layer(DefaultBodyLimit::max(crate::attachments::MAX)))
        .route("/call/{cmd}", post(call))
        .route("/terminal", get(terminal))
        .fallback(page)
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state);
    let _ = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await;
}

/// The one answer to a phone while the Mac's first-start setup is not finished; src/transport.ts knows it by its status.
const SETTING_UP: &str = "Harness on the Mac is still being set up. Try again once that is done.";

/// Whether the Mac's setup is finished. Until it is, this runs the Mac window's own check, one at a time and at most
/// every 2 seconds, so the answer does not depend on the window polling (it stops when hidden to the tray or before
/// it first loads). A request that arrives during a check waits for it, so only a check that found something missing
/// refuses the phone; the phone page sends several requests at once as it loads.
async fn setup_done(app: &AppHandle) -> bool {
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

fn reply(status: StatusCode, message: &str) -> Response {
    (status, [(CONTENT_TYPE, "application/json")], serde_json::Value::from(message).to_string()).into_response()
}

/// Constant time for equal lengths; the length is not secret.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn sent_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE_NAME)?.strip_prefix('='))
}

/// What `guard` found out about a request, for the handlers behind it.
#[derive(Clone)]
struct Who {
    access: Access,
    /// Who Tailscale says is calling, on the Tailscale address.
    peer: Option<Peer>,
    /// The login signed in to Tailscale on this Mac, on the Tailscale address.
    owner: Option<String>,
}

/// What `guard` does with a request.
#[derive(Debug, PartialEq, Eq)]
enum Admit {
    /// On to its route, with this access.
    Pass(Access),
    /// The pairing page, with a note.
    PairPage(&'static str),
    Refuse,
}

/// `/pair` and `PUBLIC` pass with no access: `pair` checks the token itself. `stranger`: Tailscale names someone
/// who is not the owner.
fn admit(decision: &Decision, get: bool, path: &str, sent: Option<bool>, stranger: bool) -> Admit {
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
const WHOIS_FOR: Duration = Duration::from_secs(60);

/// Who Tailscale says is at `ip`, kept for `WHOIS_FOR`. None when nobody is signed in there, or Tailscale did not
/// answer (not kept, so the next request asks again).
async fn whois(ip: IpAddr) -> Option<Peer> {
    static KNOWN: LazyLock<Mutex<HashMap<IpAddr, (Instant, Option<Peer>)>>> = LazyLock::new(Default::default);
    if let Some((at, peer)) = KNOWN.lock().ok()?.get(&ip) {
        if at.elapsed() < WHOIS_FOR {
            return peer.clone();
        }
    }
    let out = tauri::async_runtime::spawn_blocking(move || tailscale(&["whois", "--json", &ip.to_string()])).await.ok()?.ok()?;
    let peer = access::parse_whois(&out);
    KNOWN.lock().ok()?.insert(ip, (Instant::now(), peer.clone()));
    peer
}

/// The person signed in to Tailscale on this Mac, and this Mac as a tailnet device. None while the server is not
/// listening on the Tailscale address.
pub async fn owner(app: &AppHandle) -> Option<Peer> {
    let ip = app.state::<Remote>().server.lock().ok()?.ip?;
    whois(ip.into()).await
}

/// Runs before every request. A page on another name that resolves to this address (DNS rebinding) sends that name
/// as Host, and a page on another site sends its own Origin, so both are refused. Then `access::decide` gives the
/// request its access, from the listener, the token and, on the Tailscale address, who Tailscale says is calling.
/// Without access only `/pair`, which checks the token itself, the pairing page at `/`, and `PUBLIC` get through.
async fn guard(State(s): State<Server>, mut req: Request, next: Next) -> Response {
    // A block, so no borrow of `req` is held across `next.run`, which would make the future not Send.
    {
        let header = |name| req.headers().get(name).map(|v| v.to_str().ok());
        if header(HOST) != Some(Some(s.host.as_str())) {
            return reply(StatusCode::FORBIDDEN, "Open the address shown under Pair phone in Harness on the Mac.");
        }
        if header(ORIGIN).is_some_and(|o| o != Some(s.origin.as_str())) {
            return reply(StatusCode::FORBIDDEN, "Requests from other sites are refused.");
        }
    }
    let switches = match with_db(&s.app.state::<Db>(), read) {
        Ok(v) => v,
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    // The server stops when both are switched off, but a connection opened before may still be kept alive.
    if !switches.listening() {
        return reply(StatusCode::SERVICE_UNAVAILABLE, "Phone access and sharing are switched off on the Mac.");
    }
    let token = &switches.token;
    let sent = sent_token(req.headers()).filter(|_| switches.phone).map(|t| same(t.as_bytes(), token.as_bytes()) && !token.is_empty());
    // Loopback never asks Tailscale: anything on this Mac can connect there and claim to be anyone.
    let (peer, owner) = match (s.listener, req.extensions().get::<ConnectInfo<SocketAddr>>()) {
        (Listener::Tailnet, Some(ConnectInfo(addr))) => (whois(addr.ip()).await, owner(&s.app).await.map(|o| o.device.login)),
        _ => (None, None),
    };
    let decision = match with_db(&s.app.state::<Db>(), |c| access::decide_with(c, s.listener, sent == Some(true), peer.as_ref(), owner.as_deref())) {
        Ok(d) => unshared(d, switches.sharing),
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    if let (Decision::Ask, Some(p), Some(ConnectInfo(addr))) = (&decision, &peer, req.extensions().get::<ConnectInfo<SocketAddr>>()) {
        ask_mac(&s.app, p, &addr.ip().to_string());
    }
    let stranger = peer.as_ref().is_some_and(|p| Some(&p.device.login) != owner.as_ref());
    let path = req.uri().path().to_string();
    match admit(&decision, req.method() == Method::GET, &path, sent, stranger) {
        Admit::Pass(access) => {
            // The page itself and /sw.js still load, so the phone can say so instead of "Can't connect".
            if access != Access::None && (path.starts_with("/call/") || path == "/terminal") && !setup_done(&s.app).await {
                return reply(StatusCode::LOCKED, SETTING_UP);
            }
            req.extensions_mut().insert(Who { access, peer, owner });
            next.run(req).await
        }
        Admit::PairPage(note) => ([(CONTENT_TYPE, "text/html; charset=utf-8")], PAIR_PAGE.replace("{note}", note)).into_response(),
        Admit::Refuse => reply(StatusCode::UNAUTHORIZED, "This phone is not paired, or its pairing token was replaced. Reload the page."),
    }
}

/// With sharing off only devices holding the token get in: the people invited, and the owner's devices that read, are
/// refused, and nobody is asked about.
fn unshared(decision: Decision, sharing: bool) -> Decision {
    match decision {
        Decision::Grant(Access::Read | Access::Guest) | Decision::Ask if !sharing => Decision::Refuse,
        d => d,
    }
}

/// Asks the Mac whether one of the owner's own devices, not paired with the token, may read: once per device, as a
/// notification, and in the window's New device dialog, which polls `device_requests`.
fn ask_mac(app: &AppHandle, peer: &Peer, ip: &str) {
    if with_db(&app.state::<Db>(), |c| shared::ask_access(c, &peer.device, ip)) == Ok(true) {
        let body = format!("{} wants to read your Harness. Allow or refuse it in Harness.", peer.device.name);
        crate::notify::send(app, "A new device wants read access", &body, serde_json::json!({}));
    }
}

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
async fn pair(State(s): State<Server>, Extension(who): Extension<Who>, headers: HeaderMap, body: String) -> Response {
    let token = match with_db(&s.app.state::<Db>(), read) {
        Ok(Switches { phone: true, token, .. }) => token,
        Ok(_) => return reply(StatusCode::SERVICE_UNAVAILABLE, "Phone access is switched off on the Mac."),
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
    let secure = if s.origin.starts_with("https:") { "; Secure" } else { "" };
    let cookie = format!("{COOKIE_NAME}={typed}; Path=/; HttpOnly; SameSite=Lax; Max-Age=34560000{secure}");
    (StatusCode::NO_CONTENT, [(SET_COOKIE, cookie)]).into_response()
}

/// On the Tailscale address the token pairs only the owner's own devices, and the device is recorded: from then on it
/// gets full access there with the token (see `access::decide`).
fn pin(app: &AppHandle, who: &Who) -> Result<(), (StatusCode, String)> {
    let peer = pairable(who).map_err(|e| (StatusCode::FORBIDDEN, e.to_string()))?;
    with_db(&app.state::<Db>(), |c| shared::pin_device(c, &peer.device)).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// The device to pair: the caller's, if signed in to Tailscale as the owner.
fn pairable(who: &Who) -> Result<&Peer, &'static str> {
    who.peer
        .as_ref()
        .filter(|p| Some(&p.device.login) == who.owner.as_ref())
        .ok_or("Only devices signed in to Tailscale as the Mac's owner can pair. Ask the owner to invite you to read.")
}

/// Runs a command for the phone, if its access label (access.rs `LABELS`) allows it for this caller and, for a guest,
/// it is about one of their chats or the projects in them (guest.rs). For Read and Guest access the command is given
/// `caller`, who is calling; for full access it gets none, meaning the owner.
async fn call(State(s): State<Server>, Extension(who): Extension<Who>, Path(cmd): Path<String>, body: Bytes) -> Response {
    let db = s.app.state::<Db>();
    let prepared = with_db(&db, |c| Ok(prepare_call(c, &who, &cmd, &body, crate::commands::files::with_worktrees)));
    let args = match prepared {
        Ok(Ok(Prepared::Run(args))) => args,
        Ok(Ok(Prepared::Skip)) => return ([(CONTENT_TYPE, "application/json")], "null").into_response(),
        Ok(Err((status, e))) => return reply(status, &e),
        Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
    };
    match invoke(&s.app, cmd.clone(), args).await {
        Ok(InvokeResponse::Ok(InvokeResponseBody::Json(json))) => {
            let json = match with_db(&db, |c| guest_answer(c, &who, &cmd, json)) {
                Ok(json) => json,
                Err(e) => return reply(StatusCode::INTERNAL_SERVER_ERROR, &e),
            };
            ([(CONTENT_TYPE, "application/json")], json).into_response()
        }
        Ok(InvokeResponse::Ok(InvokeResponseBody::Raw(bytes))) => bytes.into_response(),
        Ok(InvokeResponse::Err(e)) => {
            (StatusCode::BAD_REQUEST, [(CONTENT_TYPE, "application/json")], e.0.to_string()).into_response()
        }
        Err((status, e)) => reply(status, &e),
    }
}

/// What `call` does with a command before running it.
#[derive(Debug, PartialEq)]
enum Prepared {
    /// Run it with these arguments.
    Run(serde_json::Value),
    /// Answer null without running it.
    Skip,
}

/// Decides whether `cmd` may run for `who` with the arguments in `body`, from the database as it is now, and gives
/// the arguments it runs with. `worktrees`: folders with their repositories' working trees added.
fn prepare_call(c: &Connection, who: &Who, cmd: &str, body: &[u8], worktrees: impl Fn(Vec<String>) -> Vec<String>) -> Result<Prepared, (StatusCode, String)> {
    match access::verdict(cmd, who.access) {
        Verdict::Run => {}
        Verdict::Skip => return Ok(Prepared::Skip),
        Verdict::Refuse(e) => return Err((StatusCode::FORBIDDEN, e)),
    }
    let mut args: serde_json::Value = serde_json::from_slice(body).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    name_caller(&mut args, who).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    if who.access == Access::Guest {
        crate::guest::check(c, &guest_login(who), cmd, &args, worktrees).map_err(|e| (StatusCode::FORBIDDEN, e))?;
    }
    Ok(Prepared::Run(args))
}

fn guest_login(who: &Who) -> String {
    who.peer.as_ref().map(|p| p.device.login.clone()).unwrap_or_default()
}

/// A command's answer as `who` gets it: for a guest a list keeps only what they may read (guest.rs `filter`).
fn guest_answer(c: &Connection, who: &Who, cmd: &str, json: String) -> Result<String, String> {
    if who.access != Access::Guest || crate::guest::scope(cmd) != crate::guest::Scope::List {
        return Ok(json);
    }
    let mut answer: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    crate::guest::filter(c, &guest_login(who), cmd, &mut answer)?;
    Ok(answer.to_string())
}

/// Sets `caller` in a command's arguments to who is calling with Read or Guest access, and takes it out for full
/// access, so nobody can name a caller themselves.
fn name_caller(args: &mut serde_json::Value, who: &Who) -> Result<(), String> {
    let Some(map) = args.as_object_mut() else { return Err("The arguments must be a JSON object.".into()) };
    map.remove("caller");
    if matches!(who.access, Access::Read | Access::Guest) {
        let peer = who.peer.clone().unwrap_or_default();
        let caller = Caller { login: peer.device.login, name: peer.name };
        map.insert("caller".into(), serde_json::to_value(caller).map_err(|e| e.to_string())?);
    }
    Ok(())
}

/// `save_attachment` for the phone and for guests, as its access label allows: the body is the image's bytes, read
/// only up to `attachments::MAX`, so an oversized upload is cut off at that size and never held whole in memory or
/// written to disk.
async fn attach(State(s): State<Server>, Extension(who): Extension<Who>, body: Result<Bytes, BytesRejection>) -> Response {
    if let Verdict::Refuse(e) = access::verdict("save_attachment", who.access) {
        return reply(StatusCode::FORBIDDEN, &e);
    }
    let body = match body {
        Ok(b) => b,
        Err(e) if e.status() == StatusCode::PAYLOAD_TOO_LARGE => return reply(e.status(), crate::attachments::TOO_LARGE),
        Err(e) => return reply(e.status(), &e.body_text()),
    };
    match tauri::async_runtime::spawn_blocking(move || crate::attachments::save(&s.app, &body)).await {
        Ok(Ok(path)) => reply(StatusCode::OK, &path),
        Ok(Err(e)) => reply(StatusCode::BAD_REQUEST, &e),
        Err(e) => reply(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Runs a command through the main window's own invoke handler, so arguments, state and errors are handled exactly
/// as for the window. The request names the window's own address, so Tauri treats it as the window's call. Callers
/// decide which commands may be run: the phone's `call` and the assistant's tools (tools.rs).
pub(crate) async fn invoke(app: &AppHandle, cmd: String, args: serde_json::Value) -> Result<InvokeResponse, (StatusCode, String)> {
    let Some(webview) = app.get_webview_window("main") else {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "The app's window is closed.".into()));
    };
    let invoke_key = app.invoke_key().to_string();
    let (tx, rx) = tokio::sync::oneshot::channel();
    // Blocking: `url` waits on the main thread, and commands that are not async run on the calling thread.
    let started = tauri::async_runtime::spawn_blocking(move || {
        let url = webview.url().map_err(|e| e.to_string())?;
        let request = InvokeRequest {
            cmd,
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url,
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key,
        };
        webview.on_message(request, Box::new(move |_, _, response, _, _| drop(tx.send(response))));
        Ok::<(), String>(())
    })
    .await;
    if let Err(e) = started.map_err(|e| e.to_string()).and_then(|r| r) {
        return Err((StatusCode::INTERNAL_SERVER_ERROR, e));
    }
    rx.await.map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "The command gave no answer.".into()))
}

#[derive(serde::Deserialize)]
struct Open {
    session: String,
    rows: u16,
    cols: u16,
}

/// Input from the phone's terminal: typed text, a new size, or a ping the page sends on becoming visible to learn
/// whether the socket still reaches the Mac (answered with `{"pong":true}`).
#[derive(Debug, PartialEq, serde::Deserialize)]
struct Input {
    data: Option<String>,
    ping: Option<bool>,
    rows: Option<u16>,
    cols: Option<u16>,
}

/// What of `input` the caller may do: with Read access only the ping.
fn allowed(input: Input, access: Access) -> Input {
    match access {
        Access::Full => input,
        _ => Input { data: None, rows: None, cols: None, ..input },
    }
}

/// Terminals show anything on the Mac, so only the owner's own devices may watch them.
fn may_watch_terminals(access: Access) -> Result<(), &'static str> {
    match access {
        Access::None => Err("This device has no access."),
        Access::Guest => Err("Terminals are not open to people invited to a chat."),
        Access::Read | Access::Full => Ok(()),
    }
}

async fn terminal(State(s): State<Server>, Extension(who): Extension<Who>, Query(open): Query<Open>, ws: WebSocketUpgrade) -> Response {
    if let Err(e) = may_watch_terminals(who.access) {
        return reply(StatusCode::FORBIDDEN, e);
    }
    ws.on_upgrade(move |socket| run_terminal(s.app, who.access, open, socket))
}

/// Does what `open_terminal`, `write_terminal`, `resize_terminal` and `close_terminal` do for the window, over one
/// socket: the first message is `{}` or `{"error": ...}`, then output arrives as binary messages and input is sent
/// as JSON text. The terminal closes with the socket. With Read access typed text and new sizes are dropped: the
/// terminal is shown, not used.
// shortcut: write and resize errors after opening are dropped, where the window shows them; send them back if missed.
async fn run_terminal(app: AppHandle, access: Access, open: Open, mut socket: WebSocket) {
    // An id of its own, so a phone can never reach a terminal the window opened.
    let id = format!("remote-{}", uuid::Uuid::new_v4());
    let terms = app.state::<Terminals>();
    let (tx, mut output) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let opened = terms.open(&id, &open.session, open.rows, open.cols, move |bytes| drop(tx.send(bytes)));
    let first = match &opened {
        Ok(()) => serde_json::json!({}),
        Err(e) => serde_json::json!({ "error": e }),
    };
    let mut epoch = app.state::<Remote>().epoch.subscribe();
    if socket.send(Message::Text(first.to_string().into())).await.is_ok() && opened.is_ok() {
        loop {
            tokio::select! {
                bytes = output.recv() => match bytes {
                    Some(b) => if socket.send(Message::Binary(b.into())).await.is_err() { break },
                    None => break,
                },
                msg = socket.recv() => match msg {
                    Some(Ok(Message::Text(text))) => {
                        let Ok(input) = serde_json::from_str::<Input>(&text).map(|i| allowed(i, access)) else { break };
                        if let Some(data) = input.data {
                            let _ = terms.write(&id, data.as_bytes());
                        }
                        if let (Some(rows), Some(cols)) = (input.rows, input.cols) {
                            let _ = terms.resize(&id, rows, cols);
                        }
                        if input.ping == Some(true)
                            && socket.send(Message::Text(r#"{"pong":true}"#.into())).await.is_err()
                        {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                _ = epoch.changed() => break,
            }
        }
    }
    let _ = terms.close(&id);
}

/// The built UI, embedded in the app at build time, as the window loads it.
async fn page(State(s): State<Server>, uri: Uri) -> Response {
    if let Some(asset) = s.app.asset_resolver().get(uri.path().to_string()) {
        return ([(CONTENT_TYPE, asset.mime_type)], asset.bytes).into_response();
    }
    #[cfg(debug_assertions)]
    if let Some((bytes, mime)) = dev_file(uri.path()) {
        return ([(CONTENT_TYPE, mime)], bytes).into_response();
    }
    reply(StatusCode::NOT_FOUND, "No such page. In a development build, run `npm run build` so there is a page to serve.")
}

/// A development build embeds no UI (the window loads it from the Vite dev server), so it serves what
/// `npm run build` last wrote to the repository's dist/ folder. Never compiled into a release build.
#[cfg(debug_assertions)]
fn dev_file(path: &str) -> Option<(Vec<u8>, String)> {
    let root = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../dist")).ok()?;
    let relative = match path.trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    // The path comes from the network: canonicalize resolves `..` and symlinks, so anything outside dist/ fails here.
    let file = std::fs::canonicalize(root.join(relative)).ok().filter(|f| f.starts_with(&root) && f.is_file())?;
    let bytes = std::fs::read(&file).ok()?;
    let mime = tauri::utils::mime_type::MimeType::parse(&bytes, &file.to_string_lossy());
    Some((bytes, mime))
}

const ASKING_NOTE: &str = "<p class=error>Harness on the Mac is asking whether this device may read. Once it is \
     allowed there, reload this page. To use Harness fully from here, pair with the token instead.</p>";

const NOT_INVITED_NOTE: &str =
    "<p class=error>You have not been invited to read this Harness. Ask its owner to invite you, then reload this page.</p>";

const REFUSED_NOTE: &str =
    "<p class=error>The token this phone had was refused. A new token may have been made on the Mac.</p>";

/// The one page served without the token: it asks for it.
const PAIR_PAGE: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="dark">
<meta name="theme-color" content="#1c1c1e">
<link rel="manifest" href="/manifest.json">
<title>Pair with Harness</title>
<style>
body { font: 16px system-ui, sans-serif; background: #1e1e1e; color: #ddd; margin: 2rem 1.25rem; max-width: 30rem; }
input, button { font: inherit; padding: .6rem; border-radius: 6px; border: 1px solid #555; }
input { width: 100%; box-sizing: border-box; background: #111; color: inherit; margin: .5rem 0 1rem; }
button { background: #2d5fa0; color: white; border: 0; }
.error { color: #f88; }
</style>
</head>
<body>
<h1>Pair with Harness</h1>
{note}
<form>
<label for=token>Pairing token, from Pair phone in Harness on the Mac</label>
<input id=token autocomplete=off autocapitalize=off spellcheck=false required>
<button>Pair</button>
</form>
<p id=message class=error role=alert></p>
<script>
const message = document.getElementById("message");
async function pair(token) {
  message.textContent = "";
  try {
    const res = await fetch("/pair", { method: "POST", body: token });
    if (res.ok) {
      // A new pairing (not the empty cookie check) shows the welcome steps again; the key is read by PhoneWelcome in src/App.tsx.
      if (token) localStorage.removeItem("phoneWelcomeDone");
      return location.reload();
    }
    if (!token) return;
    message.textContent = res.status === 401
      ? "The Mac refused this token. Check it against Pair phone in Harness on the Mac."
      : "The Mac answered: " + (await res.json());
  } catch {
    message.textContent = "Cannot reach the Mac. Check that Tailscale is on, on this phone and on the Mac, and that Harness is open there with phone access switched on.";
  }
}
document.querySelector("form").onsubmit = (e) => {
  e.preventDefault();
  pair(document.getElementById("token").value);
};
// The QR code in the Pair phone dialog opens this address with the token after the # sign. Take it out of the address
// at once, so it is not left in the address bar, history or a bookmark, and send it as if typed. Only sent, never put
// in the page.
const fromLink = location.hash.slice(1);
if (fromLink) {
  history.replaceState(null, "", location.pathname + location.search);
  pair(fromLink);
} else {
  // An empty token asks the Mac to check the cookie this phone may already hold; see `pair` in remote.rs.
  pair("");
}
</script>
</body>
</html>
"##;

#[cfg(test)]
mod tests;
