//! The warnings the app shows about the machine and its accounts.

use super::*;
use harness_core::command_runs::{memory_use, MemoryUser, SystemProcesses};

/// A problem the sidebar's status orb shows. It goes to the phone too: never a token, address or host name.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Warning {
    pub(super) title: String,
    pub(super) description: String,
    /// When it clears by itself (Unix seconds), which the page adds in local time.
    pub(super) resets_at: Option<u64>,
    /// The largest users of memory, largest first, which the page lists under the description; empty for any other warning.
    pub(super) memory_users: Vec<MemoryUser>,
}

/// Share of a usage limit at which an account in use is a warning.
pub(super) const NEAR_LIMIT: f64 = 90.0;

/// The status orb's list; empty when all is well.
#[tauri::command(async)]
pub(crate) fn health(app: AppHandle) -> Result<Vec<Warning>, String> {
    let mut out = Vec::new();
    let warn = |title: String, description: String, resets_at| Warning { title, description, resets_at, memory_users: vec![] };
    if let Some(free) = crate::git::free_space(&home(&app)?).filter(|&f| f < crate::git::LOW_DISK) {
        out.push(warn(
            "The Mac's disk is nearly full".into(),
            format!(
                "{:.1} GB free on the Mac's disk. When it gets close to full, macOS quits apps to make room, the VPN app \
                 the phone connects through among them. Empty the Trash and delete large files you no longer need.",
                free as f64 / 1e9
            ),
            None,
        ));
    }
    out.extend(memory_warning(queue::memory_held(), || memory_use(&SystemProcesses, &agent_group_names())));
    if remote::phone_cut_off(&app) && remote::relay_origin(&app).is_none() {
        out.push(warn(
            "The phone needs a relay".into(),
            "Phone access is switched on, but this Mac has no relay. Harness no longer runs a shared one. On the Mac, \
             open Settings → Remote work to set up your own on a free Cloudflare account, then pair the phone again."
                .into(),
            None,
        ));
    } else if remote::phone_cut_off(&app) {
        out.push(warn(
            "The phone cannot connect".into(),
            "Phone access is switched on, but Harness is not connected to its relay. Open Pair phone to see why; \
             most often this Mac is offline."
                .into(),
            None,
        ));
    }
    // The accounts in use: those of the running tmux sessions, the main login for a session started without one.
    let mut in_use: Vec<String> = tmux::sessions().iter().map(|s| tmux::account(s).unwrap_or_else(|| accounts::MAIN.into())).collect();
    in_use.sort();
    in_use.dedup();
    let now = usage::now();
    for account in in_use {
        let name = if account == accounts::MAIN { "Main login" } else { account.as_str() };
        let (limited, windows) = with_db(&app.state::<Db>(), |c| Ok((usage::limited_until(c, &account, now, usage::HARD_LIMIT)?, usage::windows(c, &account)?)))?;
        if let Some(until) = limited {
            out.push(warn(
                format!("{name} has reached its Claude usage limit"),
                format!(
                    "Sessions on {name} get no answers from Claude until the limit resets. Queue workers and \
                     conversations of projects set to Automatic move to another account with usage left within a \
                     minute; for other sessions, choose another account in the project's settings."
                ),
                Some(until),
            ));
            continue;
        }
        for (used, resets, window) in windows {
            if used >= NEAR_LIMIT && resets > now {
                out.push(warn(
                    format!("{name} has used {used:.0}% of its {window} Claude limit"),
                    format!("At 100%, sessions on {name} get no answers from Claude until the limit resets."),
                    Some(resets),
                ));
            }
        }
    }
    Ok(out)
}
