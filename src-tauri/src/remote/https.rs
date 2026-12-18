//! The HTTPS address that `tailscale serve` gives the loopback listener.

use super::*;

/// Gives the server an HTTPS address on this Mac's tailnet name, through `tailscale serve` (tailnet only, never
/// funnel). `--bg` keeps it in Tailscale's settings until `stop_https` removes it; only Harness's own entry is
/// added or removed. Returns the name and the loopback server.
pub(super) fn start_https(app: &AppHandle) -> Result<(String, JoinHandle<()>), String> {
    let status: serde_json::Value =
        serde_json::from_str(&tailscale(&["status", "--json"])?).map_err(|e| e.to_string())?;
    let name = status["Self"]["DNSName"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_string();
    let certs = status["CertDomains"]
        .as_array()
        .is_some_and(|d| d.iter().any(|d| d == name.as_str()));
    if name.is_empty() || !certs {
        return Err("Turn on MagicDNS and HTTPS certificates in the DNS page of the Tailscale admin console, then \
                    switch phone access off and on here."
            .to_string());
    }
    // Before `serve`, so a failure here leaves nothing behind in Tailscale.
    let listener = listen((Ipv4Addr::LOCALHOST, PORT))
        .map_err(|e| format!("Could not listen on 127.0.0.1:{PORT}: {e}"))?;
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
    let task = tauri::async_runtime::spawn(serve(
        app.clone(),
        Listener::Loopback,
        host.clone(),
        format!("https://{host}"),
        listener,
    ));
    Ok((name, task))
}

pub(super) fn stop_https(server: &mut Running) {
    let Some((name, task)) = server.https.take() else {
        return;
    };
    task.abort();
    if serve_entry(&name) == Ok(Some(true)) {
        let _ = tailscale(&["serve", &format!("--https={HTTPS_PORT}"), "off"]);
    }
}
