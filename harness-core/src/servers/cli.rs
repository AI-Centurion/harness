//! `harness server [--user-facing] [--wait] [--database <name>] <name> <url> "<command>"` and
//! `harness server stop <name>`: reads the arguments, finds the agent that ran it, and starts the server (`start`) or
//! stops one of its project's (`stop`).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::{open_in_browser, preview_database, start, waiting, Started};
use crate::db;

/// The longest a server's name may be.
pub(super) const MAX_NAME_CHARS: usize = 64;

/// The flag that makes a server one for the user to look at.
const USER_FACING: &str = "--user-facing";

/// The flag that makes the command return only once the server's address answers.
const WAIT: &str = "--wait";

/// The flag before the name of the database to drop with the server.
const DATABASE: &str = "--database";

/// What `harness server` starts: the server's name, its address, the shell command that runs it, whether it is for the
/// user to look at, whether to wait until its address answers, and the database made for it, dropped with it.
pub struct Launch<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub command: &'a str,
    pub user_facing: bool,
    pub wait: bool,
    pub database: Option<&'a str>,
}

/// `harness server [--user-facing] [--wait] [--database <name>] <name> <url> "<command>"`, run by a queue worker or
/// a conversation: starts the server (`start`) for the caller's project and item, and says where it runs, its process id, and how long it lasts.
pub fn server_cli(args: &[String]) -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    // Starting takes three arguments, so a server named `stop` can still be started.
    if let [stop, name] = args {
        if stop == "stop" {
            return stop_for_caller(name, &home, crate::cli::caller_pane());
        }
    }
    let launch = parse(args)?;
    check_launch(&launch)?;
    start_for_caller(&launch, &home, crate::cli::caller_pane(), std::env::current_dir, open_in_browser)
}

/// Starts `launch` for the item whose agent runs in tmux pane `pane`, from the folder `cwd` gives, with the app's
/// database under home folder `home`; hands its address to `open` when `start` says to open it in the browser, and
/// says where it runs (`started_reply`), once it answers when `launch` says to wait.
pub(super) fn start_for_caller(launch: &Launch, home: &str, pane: Option<String>, cwd: impl FnOnce() -> std::io::Result<PathBuf>, open: impl FnOnce(&str)) -> Result<String, String> {
    let conn = crate::cli::app_db_in(home)?;
    let (project, item) = caller(&conn, pane)?;
    let cwd = cwd().map_err(|e| e.to_string())?;
    let started = start(&conn, Path::new(home), &project, item, launch, &cwd)?;
    if started.opens_browser {
        open(&started.server.url);
    }
    if launch.wait {
        waiting::wait_until_it_answers(&started.server)?;
        return Ok(format!("{} It answers now.", started_reply(&started)));
    }
    Ok(started_reply(&started))
}

/// Stops the server called `name` of the project of the agent in tmux pane `pane`, user-facing or not, and deletes its
/// copy, its database and its row (`stop`), with the app's database under home folder `home`. Names the project's
/// servers when there is none called `name`.
pub(super) fn stop_for_caller(name: &str, home: &str, pane: Option<String>) -> Result<String, String> {
    let conn = crate::cli::app_db_in(home)?;
    let (project, _) = caller(&conn, pane)?;
    let Some(server) = db::server_named(&conn, &project, name)? else {
        let names = db::server_names_of_project(&conn, &project)?;
        let known = if names.is_empty() { "This project has no servers.".to_string() } else { format!("This project's servers: {}.", names.join(", ")) };
        return Err(format!("No server is called {name}. {known}"));
    };
    if server.run_id.is_some() {
        return Err(format!("{name} runs on a GitHub runner. The user can stop it from the project's row, and the task that started it can stop it there."));
    }
    super::stop(&conn, Path::new(home), &server)?;
    let dropped = server.database.map_or_else(String::new, |d| format!(" Dropped its database {d}."));
    Ok(format!("Stopped {name} and deleted its copy of the working tree.{dropped}"))
}

/// `harness server`'s arguments: `--user-facing`, `--wait` and `--database <name>` anywhere, and the name, address and
/// command in that order.
pub(super) fn parse(args: &[String]) -> Result<Launch<'_>, String> {
    let mut rest: Vec<&str> = args.iter().map(String::as_str).collect();
    let database = take_database(&mut rest)?;
    let has = |flag: &str| rest.contains(&flag);
    let (user_facing, wait) = (has(USER_FACING), has(WAIT));
    rest.retain(|a| ![USER_FACING, WAIT].contains(a));
    let [name, url, command] = rest[..] else { return Err(crate::usage("server")) };
    Ok(Launch { name, url, command, user_facing, wait, database })
}

/// Removes `--database` and the name after it from `args`, and gives the name; None when the flag is not there.
fn take_database<'a>(args: &mut Vec<&'a str>) -> Result<Option<&'a str>, String> {
    match args.iter().position(|a| *a == DATABASE) {
        Some(at) if at + 1 < args.len() => Ok(args.drain(at..at + 2).nth(1)),
        Some(_) => Err(crate::usage("server")),
        None => Ok(None),
    }
}

/// What `harness server` tells the agent once the server started.
pub(super) fn started_reply(started: &Started) -> String {
    let s = &started.server;
    let (name, url, folder, pid) = (&s.name, &s.url, &s.folder, s.pid);
    let lasts = if s.user_facing {
        format!("It keeps running after you finish, until the user deletes it from the project's row, archives this task or ends you. To stop it sooner, run `harness-command server stop {name}`.")
    } else {
        format!("It is yours alone: the user does not see it, and it stops when you end. To stop it sooner, run `harness-command server stop {name}`.")
    };
    let opened = if started.opens_browser { " Harness opens it in the user's browser once it answers." } else { "" };
    let dropped = s.database.as_ref().map_or_else(String::new, |d| format!(" The database {d} is dropped with it."));
    format!("{name} runs at {url} as process {pid} from a copy of this folder at {folder}, apart from you. {lasts}{dropped}{opened} Its output goes to {folder}/server.log.")
}

/// Checks `harness server`'s arguments: a name of letters, digits, `.`, `_` and `-` that does not start with `.`, an
/// http(s) address with a host, a command, and a database Harness may drop, if any (`preview_database::check_name`).
pub fn check_launch(launch: &Launch) -> Result<(), String> {
    let name = launch.name;
    let allowed = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if name.is_empty() || name.starts_with('.') || !allowed || name.chars().count() > MAX_NAME_CHARS {
        return Err(format!("\"{name}\" is no server name: use up to {MAX_NAME_CHARS} letters, digits, dots, dashes and underscores, not starting with a dot."));
    }
    if !is_web_address(launch.url) {
        return Err(format!("{} is not an http or https address.", launch.url));
    }
    if launch.command.trim().is_empty() {
        return Err("The command is empty.".into());
    }
    launch.database.map_or(Ok(()), preview_database::check_name)
}

/// Whether `url` is an http(s) address with a host and no whitespace.
pub(crate) fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    !host.is_empty() && !url.contains(char::is_whitespace)
}

/// The project and queue item of the queue worker or conversation in tmux pane `pane`.
pub(super) fn caller(conn: &Connection, pane: Option<String>) -> Result<(String, i64), String> {
    let pane = pane.ok_or("Not run by Harness: only a Harness worker or conversation can start or stop a server.")?;
    let item = db::pane_item(conn, &pane)?.ok_or("This pane is not a Harness worker or conversation: only those can start or stop a server.")?;
    Ok((db::queue_item(conn, item)?.project_id, item))
}
