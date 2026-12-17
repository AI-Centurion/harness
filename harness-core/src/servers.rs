//! Servers an agent leaves running for the user to look at. `harness server <name> <url> "<command>"` copies the
//! working tree it runs in and starts the command on the copy, apart from the agent: a server never holds a working
//! tree of the pools, and keeps running when its agent ends or its tree goes to another agent. The project's row lists
//! a project's servers, where Delete stops one and deletes its copy (`stop`).

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::db;

/// The longest a server's name may be.
const MAX_NAME_CHARS: usize = 64;

/// How long a server has to end after SIGTERM before its processes are killed.
const STOP_GRACE: Duration = Duration::from_secs(3);

/// The server shells this process started (`spawn`) and has not reaped yet. Only these are reaped (`is_running`): a
/// pid reaped once can go to another child of this process, whose own wait would then fail.
static UNREAPED: Mutex<Vec<libc::pid_t>> = Mutex::new(Vec::new());

/// The folder under `home` holding every server's folder: `<project id>/<name>`, with the copy of the working tree in
/// `tree` and the server's output in `server.log`.
pub fn servers_root(home: &Path) -> PathBuf {
    home.join("harness-harness/servers")
}

/// What `harness server` starts: the server's name, its address and the shell command that runs it.
pub struct Launch<'a> {
    pub name: &'a str,
    pub url: &'a str,
    pub command: &'a str,
}

/// `harness server <name> <url> "<command>"`, run by a queue worker or a conversation: starts the server (`start`) for
/// the caller's project and says where it runs.
pub fn server_cli(args: &[String]) -> Result<String, String> {
    let [name, url, command] = args else { return Err(crate::usage("server")) };
    let launch = Launch { name, url, command };
    check_launch(&launch)?;
    let conn = crate::cli::app_db()?;
    let project = caller_project(&conn, crate::cli::caller_pane())?;
    let home = std::env::var("HOME").map_err(|_| "HOME is not set.".to_string())?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let server = start(&conn, Path::new(&home), &project, &launch, &cwd)?;
    Ok(format!(
        "{} runs at {} from a copy of this folder at {}, apart from you: it keeps running after you end, until the user deletes it from the project's row. Its output goes to {}/server.log.",
        server.name, server.url, server.folder, server.folder
    ))
}

/// Checks `harness server`'s arguments: a name of letters, digits, `.`, `_` and `-` that does not start with `.`, an
/// http(s) address with a host, and a command.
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
    Ok(())
}

/// Whether `url` is an http(s) address with a host and no whitespace.
fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    !host.is_empty() && !url.contains(char::is_whitespace)
}

/// The project of the queue worker or conversation in tmux pane `pane`.
fn caller_project(conn: &Connection, pane: Option<String>) -> Result<String, String> {
    let pane = pane.ok_or("Not run by Harness: only a Harness worker or conversation can start a server.")?;
    let item = db::pane_item(conn, &pane)?.ok_or("This pane is not a Harness worker or conversation: only those can start a server.")?;
    Ok(db::queue_item(conn, item)?.project_id)
}

/// Starts server `launch` of project `project` from a copy of the git working tree `cwd` is in (all of `cwd` outside
/// one), in the same folder of the copy as `cwd`, and records it. A server of the project already running under the
/// name is stopped and deleted first.
pub fn start(conn: &Connection, home: &Path, project: &str, launch: &Launch, cwd: &Path) -> Result<db::Server, String> {
    if let Some(old) = db::server_named(conn, project, launch.name)? {
        stop(conn, home, &old)?;
    }
    let folder = servers_root(home).join(project).join(launch.name);
    // A folder left without a row, as when Harness stopped mid-start.
    remove_folder(home, &folder)?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("Could not make {}: {e}", folder.display()))?;
    let started = copy_and_spawn(home, &folder, launch.command, cwd);
    let pid = started.inspect_err(|_| _ = std::fs::remove_dir_all(&folder))?;
    db::add_server(conn, project, launch.name, launch.url, pid, &folder.to_string_lossy(), branch_of(cwd).as_deref())
}

/// The branch checked out in the git working tree `cwd` is in, or its short commit hash on a detached HEAD; None when
/// `cwd` is in no working tree or it has no commit.
fn branch_of(cwd: &Path) -> Option<String> {
    let git = |args: &[&str]| crate::git::run("git", cwd, args).ok().map(|out| out.trim().to_string());
    match git(&["rev-parse", "--abbrev-ref", "HEAD"])? {
        head if head == "HEAD" => git(&["rev-parse", "--short", "HEAD"]),
        branch => Some(branch),
    }
}

/// Copies the working tree `cwd` is in to `folder`/tree (`copy_tree`) and starts `command` in the copy's folder that
/// matches `cwd` (`spawn`), with its output in `folder`/server.log; gives the server's process id.
fn copy_and_spawn(home: &Path, folder: &Path, command: &str, cwd: &Path) -> Result<u32, String> {
    let (source, inner) = tree_of(cwd);
    let tree = folder.join("tree");
    copy_tree(&source, &tree, &[source.clone(), crate::git::caches_root(home)])?;
    let log = folder.join("server.log");
    let log = File::create(&log).map_err(|e| format!("Could not make {}: {e}", log.display()))?;
    spawn(command, &tree.join(inner), log)
}

/// The top of the git working tree `cwd` is in, and `cwd`'s path inside it; `cwd` itself and an empty path when it is
/// in none.
fn tree_of(cwd: &Path) -> (PathBuf, PathBuf) {
    let cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let top = crate::git::run("git", &cwd, &["rev-parse", "--show-toplevel"]).ok().map(|t| PathBuf::from(t.trim()));
    let inner = top.as_deref().and_then(|t| cwd.strip_prefix(t).ok()).map(Path::to_path_buf);
    match (top, inner) {
        (Some(top), Some(inner)) => (top, inner),
        _ => (cwd, PathBuf::new()),
    }
}

/// Copies folder `source` to `dest` (`clone_path`) as the server's own: without `.git`, which leads back to the working
/// tree's repository, and with each link to a folder under one of `roots` (the working tree, and the build caches its
/// `target` links to) replaced by a copy of what it leads to, so the server keeps running when the working tree or
/// the cache changes or goes.
pub fn copy_tree(source: &Path, dest: &Path, roots: &[PathBuf]) -> Result<(), String> {
    clone_path(source, dest)?;
    remove_any(&dest.join(".git"))?;
    own_links(dest, roots)
}

/// Deletes `path`, a folder with everything in it or a file; nothing when it does not exist.
fn remove_any(path: &Path) -> Result<(), String> {
    let removed = if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
    match removed {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not delete {}: {e}", path.display())),
        _ => Ok(()),
    }
}

/// Copies `from` to `to`, a path that does not exist yet, keeping links as links: as a clone that shares the disk
/// blocks until either side changes, or as a plain copy where the disk cannot clone.
fn clone_path(from: &Path, to: &Path) -> Result<(), String> {
    let cp = |flags: &str| crate::git::run("cp", Path::new("/"), &[flags, &from.to_string_lossy(), &to.to_string_lossy()]);
    cp("-cR")
        .or_else(|_| {
            let _ = std::fs::remove_dir_all(to);
            cp("-R")
        })
        .map(drop)
        .map_err(|e| format!("Could not copy {} to {}: {e}", from.display(), to.display()))
}

/// Replaces each link under `folder` whose absolute target is under one of `roots` with a copy of what it leads to.
/// Links are not followed, so a copied folder is searched too.
fn own_links(folder: &Path, roots: &[PathBuf]) -> Result<(), String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("Could not read {}: {e}", folder.display()))?;
    for path in entries.flatten().map(|e| e.path()) {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            own_links(&path, roots)?;
            continue;
        }
        let target = meta.is_symlink().then(|| std::fs::read_link(&path).ok()).flatten();
        let Some(target) = target.filter(|t| leads_into(t, roots)) else { continue };
        std::fs::remove_file(&path).map_err(|e| format!("Could not delete the link {}: {e}", path.display()))?;
        clone_path(&target, &path)?;
        if target.is_dir() {
            own_links(&path, roots)?;
        }
    }
    Ok(())
}

/// Whether a link's `target` is an absolute path to something that exists under one of `roots`.
fn leads_into(target: &Path, roots: &[PathBuf]) -> bool {
    target.is_absolute() && target.exists() && roots.iter().any(|r| target.starts_with(r))
}

/// Starts `command` with `sh` in `dir`, with no input and its output in `log`, in a process group of its own, so it
/// outlives the agent's command and `stop` can end every process it started; gives the shell's process id.
fn spawn(command: &str, dir: &Path, log: File) -> Result<u32, String> {
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let child = Command::new("/bin/sh").arg("-c").arg(command).current_dir(dir).stdin(Stdio::null()).stdout(log).stderr(err).process_group(0).spawn();
    let pid = child.map(|c| c.id()).map_err(|e| format!("Could not start the server in {}: {e}", dir.display()))?;
    unreaped().extend(libc::pid_t::try_from(pid));
    Ok(pid)
}

/// `UNREAPED`, locked; a panic while it was held leaves a list that is still whole.
fn unreaped() -> std::sync::MutexGuard<'static, Vec<libc::pid_t>> {
    UNREAPED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Reaps `pid` if this process started it as a server (`UNREAPED`) and it has ended.
fn reap(pid: libc::pid_t) {
    let mut unreaped = unreaped();
    let Some(i) = unreaped.iter().position(|&p| p == pid) else { return };
    // SAFETY: waitpid with WNOHANG only reads and clears the state of a child of ours.
    if unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) } == pid {
        unreaped.swap_remove(i);
    }
}

/// Whether process `pid` runs as the leader of its own process group, as a server's shell does (`spawn`). Reaps it
/// first if this process started it (`reap`), so a server that ended is not seen running as a zombie.
// shortcut: a pid the system gave to another group leader after the server ended reads as the server. Record the
// process's start time with the row and compare it if that ever matters.
pub fn is_running(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return false };
    reap(pid);
    // SAFETY: getpgid only reads process state.
    pid > 0 && unsafe { libc::getpgid(pid) } == pid
}

/// Stops `server` and deletes its folder (`end`), then its row.
pub fn stop(conn: &Connection, home: &Path, server: &db::Server) -> Result<(), String> {
    end(home, server)?;
    db::delete_server(conn, server.id)
}

/// Stops `server` (`end_group`) when it runs and deletes its folder, leaving its row: what `stop` does without the
/// database, for a caller that should not hold it the seconds a server may take to end.
pub fn end(home: &Path, server: &db::Server) -> Result<(), String> {
    if is_running(server.pid) {
        end_group(server.pid);
    }
    remove_folder(home, Path::new(&server.folder))
}

/// Sends SIGTERM to process group `pid`, waits up to `STOP_GRACE` for its leader to end, then sends SIGKILL to what
/// is left of the group.
fn end_group(pid: u32) {
    let group = -(pid as libc::pid_t);
    // SAFETY: kill only sends a signal.
    unsafe { libc::kill(group, libc::SIGTERM) };
    let until = Instant::now() + STOP_GRACE;
    while is_running(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    // SAFETY: as above; the group may be gone, which kill reports and nothing needs.
    unsafe { libc::kill(group, libc::SIGKILL) };
    // Reaps the leader if this process started it.
    is_running(pid);
}

/// Deletes `folder` and everything in it, when it is a folder under `servers_root`; nothing when it does not exist.
fn remove_folder(home: &Path, folder: &Path) -> Result<(), String> {
    let root = servers_root(home);
    if !folder.starts_with(&root) || folder == root {
        return Err(format!("{} is not a server's folder, so Harness does not delete it.", folder.display()));
    }
    match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Could not delete {}: {e}", folder.display())),
        _ => Ok(()),
    }
}

/// Every server, each with whether it still runs (`is_running`), for the projects' rows.
pub fn listed(conn: &Connection) -> Result<Vec<db::Server>, String> {
    let mut servers = db::all_servers(conn)?;
    for s in &mut servers {
        s.running = is_running(s.pid);
    }
    Ok(servers)
}

#[cfg(test)]
mod tests;
