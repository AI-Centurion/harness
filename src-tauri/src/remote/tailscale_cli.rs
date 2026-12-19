//! Running Tailscale's command-line tool, and binding a listener.

use super::*;

pub(super) fn listen(addr: (Ipv4Addr, u16)) -> std::io::Result<std::net::TcpListener> {
    std::net::TcpListener::bind(addr).and_then(|l| l.set_nonblocking(true).map(|()| l))
}

/// Runs the Tailscale command-line tool: from the PATH, else from the Tailscale app.
pub(crate) fn tailscale(args: &[&str]) -> Result<String, String> {
    // The Tailscale app's binary starts its GUI instead of answering unless it sees a terminal variable, and an app
    // started by macOS has none.
    let run = |program| {
        std::process::Command::new(program)
            .args(args)
            .env("TERM", "dumb")
            .stdin(std::process::Stdio::null())
            .output()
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
        return Err(format!(
            "Tailscale answered: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Whether the HTTPS port of `name` is set up in `tailscale serve`: None when free, Some(true) when as Harness sets
/// it up, Some(false) when the user has put something else there.
pub(super) fn serve_entry(name: &str) -> Result<Option<bool>, String> {
    let status: serde_json::Value =
        serde_json::from_str(&tailscale(&["serve", "status", "--json"])?)
            .map_err(|e| e.to_string())?;
    if status["TCP"][HTTPS_PORT.to_string()].is_null() {
        return Ok(None);
    }
    let handlers = &status["Web"][format!("{name}:{HTTPS_PORT}")]["Handlers"];
    Ok(Some(
        handlers.as_object().is_some_and(|h| h.len() == 1) && handlers["/"]["Proxy"] == BACKEND,
    ))
}
