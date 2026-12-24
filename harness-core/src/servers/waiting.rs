//! `harness server --wait`: waiting for a started server's address to answer.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::group_alive;
use crate::db::Server;
use crate::pr::report::{last_lines, strip_colour, LOG_LINES};

/// How often the address is tried, and how long the wait lasts: under the 2 minutes an agent's command may take by
/// default, so the agent gets the message rather than a killed command.
const TRY_EVERY: Duration = Duration::from_millis(250);
const WAIT_LIMIT: Duration = Duration::from_secs(90);

/// How much of the end of a server's log is read for its last lines.
const LOG_BYTES: u64 = 64 * 1024;

/// Whether a server answers at `url`, whatever the page's status, but for the ones a proxy in front of a server that is
/// not up yet gives (502, 503, 504). A certificate the Mac does not trust is fine, as a development server's often is.
pub(super) fn answers(url: &str) -> bool {
    let curl = Command::new("/usr/bin/curl").args(["-q", "-s", "-k", "-o", "/dev/null", "--max-time", "2", "-w", "%{http_code}", "--", url]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    curl.is_ok_and(|out| out.status.success() && !matches!(&out.stdout[..], b"502" | b"503" | b"504"))
}

/// Waits until `server` answers (`answers`); fails with the end of its log when all its processes have ended or it did
/// not answer within `WAIT_LIMIT`. One that did not answer in time is left running, as it may still be building.
pub(super) fn wait_until_it_answers(server: &Server) -> Result<(), String> {
    wait_for(server, WAIT_LIMIT, answers)
}

/// `wait_until_it_answers` for at most `limit`, asking `answers` whether the address answers.
pub(super) fn wait_for(server: &Server, limit: Duration, answers: impl Fn(&str) -> bool) -> Result<(), String> {
    let (name, url) = (&server.name, &server.url);
    let start = Instant::now();
    loop {
        let answered = answers(url);
        // Read after the answer, so an answer from another program once this server ended does not count.
        if !libc::pid_t::try_from(server.pid).is_ok_and(group_alive) {
            return Err(format!("{name} exited before {url} answered. Fix what its log shows, then run the command again.\n{}", log_end(server)));
        }
        if answered {
            return Ok(());
        }
        if start.elapsed() >= limit {
            return Err(format!(
                "{name} did not answer at {url} within {} seconds. It is still running as process {}: if its log shows it is still starting, give it more time; if it listens at another address, start it again with that one. To stop it, run `harness-command server stop {name}`.\n{}",
                limit.as_secs(),
                server.pid,
                log_end(server)
            ));
        }
        std::thread::sleep(TRY_EVERY);
    }
}

/// The last lines of `server`'s log under a line naming the file, or that it is empty.
fn log_end(server: &Server) -> String {
    let path = Path::new(&server.folder).join("server.log");
    let text = match read_end(&path) {
        Ok(text) => text,
        Err(e) => return format!("Could not read {}: {e}", path.display()),
    };
    let lines: Vec<String> = text.trim_end().lines().map(strip_colour).collect();
    if lines.is_empty() {
        return format!("Its log, {}, is empty.", path.display());
    }
    format!("--- end of {} ---\n{}", path.display(), last_lines(&lines, LOG_LINES))
}

/// The last `LOG_BYTES` of the file at `path`.
fn read_end(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(LOG_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut end = Vec::new();
    file.read_to_end(&mut end)?;
    Ok(String::from_utf8_lossy(&end).into_owned())
}
