//! Starting, stopping and restarting the server as the switches change.

use super::*;

/// Starts, stops or moves the server to match the setting and the Tailscale address, and returns the result.
pub fn refresh(app: &AppHandle) -> Result<Status, String> {
    let switches = with_db(&app.state::<Db>(), read)?;
    let remote = app.state::<Remote>();
    let mut server = remote.server.lock().map_err(|e| e.to_string())?;
    let (ip, ip_error) = match if switches.listening() {
        tailscale_ip(server.ip)
    } else {
        Ok(None)
    } {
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
                    server.task = Some(tauri::async_runtime::spawn(serve(
                        app.clone(),
                        Listener::Tailnet,
                        host.clone(),
                        origin,
                        listener,
                    )));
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
        https_url: server
            .https
            .as_ref()
            .map(|(name, _)| format!("https://{name}:{HTTPS_PORT}/")),
        https_error: server.https_error.clone(),
        token: if switches.phone {
            switches.token
        } else {
            String::new()
        },
        error: server.error.clone(),
    })
}

/// Sets up the HTTPS address, which only a phone uses, as the server starts or phone access is switched on, and takes
/// it down and closes the phones' terminals as phone access is switched off.
pub(super) fn apply_phone(
    app: &AppHandle,
    remote: &Remote,
    server: &mut Running,
    phone: bool,
    restarted: bool,
) {
    match https_step(
        phone,
        server.phone,
        restarted,
        server.ip.is_some(),
        server.https.is_some(),
    ) {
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
pub(super) enum HttpsStep {
    Start,
    Stop,
    Keep,
}

/// What `apply_phone` does. `was`: phone access as last applied.
// shortcut: started only as the server starts or phone access goes on; a fix made in Tailscale needs phone access
// switched off and on, as the message says. Retry on each refresh if that proves a nuisance.
pub(super) fn https_step(
    phone: bool,
    was: bool,
    restarted: bool,
    listening: bool,
    https: bool,
) -> HttpsStep {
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
