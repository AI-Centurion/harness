//! Servers agents start. `harness server [--user-facing] [--wait] <name> <url> "<command>"` (cli.rs) copies the working tree it
//! runs in and starts the command on the copy, apart from the agent: a server never holds a working tree of the pools.
//! A user-facing server is for the user to look at: the project's row lists it, where Delete stops it and deletes its
//! copy (`stop`), and it keeps running when its agent ends. Any other is the agent's own, for its tests and builds:
//! hidden, and stopped when its agent ends. A user-facing server is stopped once its queue item is archived, or when
//! the user ends its agent, which makes it the agent's own (`db::make_servers_agents_own`). The app's
//! queue watcher does both (`stop_ended_servers`), and ends the processes and deletes the folders no server owns
//! (`sweep_folders`). `harness server stop <name>` stops either kind of server of the agent's project the same way.

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::Connection;

use crate::db;

mod browser;
mod cli;
mod ending;
mod leftover_processes;
mod preview_database;
mod sweep;
mod waiting;
pub use browser::open_in_browser;
pub(crate) use cli::is_web_address;
pub use cli::{check_launch, server_cli, Launch};
pub use ending::{servers_to_stop, stop_ended_servers};
pub use sweep::sweep_folders;

/// How long a server has to end after SIGTERM before its processes are killed.
const STOP_GRACE: Duration = Duration::from_secs(3);

/// The server shells this process started (`spawn`) and has not reaped yet. Only these are reaped (`is_running`): a
/// pid reaped once can go to another child of this process, whose own wait would then fail.
static UNREAPED: Mutex<Vec<libc::pid_t>> = Mutex::new(Vec::new());

/// The folder under `home` holding every server's folder: `<project id>/<name>`, with the copy of the working tree in
/// `tree` and the server's output in `server.log`. A development build has its own: it has its own database too, so in
/// a shared folder it would take the installed app's servers for ones nobody owns (`sweep_folders`).
pub fn servers_root(home: &Path) -> PathBuf {
    home.join(if cfg!(debug_assertions) { "harness-harness/servers-dev" } else { "harness-harness/servers" })
}

/// Starts server `launch` of project `project`, for the agent of queue item `item`, from a copy of the git working tree
/// `cwd` is in (all of `cwd` outside one), in the same folder of the copy as `cwd`, and records it. A server of the
/// project already running under the name is stopped and deleted first, but its database stays for the new one unless
/// `launch` names another. A launch that is to be waited for fails when its address still answers after that, as the
/// wait could not tell the new server from the program that answers.
pub fn start(conn: &Connection, home: &Path, project: &str, item: i64, launch: &Launch, cwd: &Path) -> Result<Started, String> {
    let old = db::server_named(conn, project, launch.name)?;
    let opens_browser = browser::should_open(launch.user_facing, old.as_ref().is_some_and(|o| is_running(o.pid)));
    let database = preview_database::database_of_new_server(conn, launch, old.as_ref())?;
    if let Some(mut old) = old {
        old.database = old.database.filter(|d| Some(d) != database.as_ref());
        stop(conn, home, &old)?;
    }
    if launch.wait && waiting::answers(launch.url) {
        return Err(format!("Another program already answers at {}, so {} was not started. Give it a port no other program uses, or leave out --wait if that is a proxy in front of it.", launch.url, launch.name));
    }
    let folder = servers_root(home).join(project).join(launch.name);
    // A folder left without a row, as when Harness stopped mid-start.
    remove_folder(home, &folder)?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("Could not make {}: {e}", folder.display()))?;
    let started = copy_and_spawn(home, &folder, launch.command, cwd);
    let pid = started.inspect_err(|_| _ = std::fs::remove_dir_all(&folder))?;
    let (folder, branch) = (folder.to_string_lossy(), branch_of(cwd));
    let new = db::NewServer { project, item, name: launch.name, url: launch.url, user_facing: launch.user_facing, pid, folder: &folder, branch: branch.as_deref(), database: database.as_deref() };
    Ok(Started { server: db::add_server(conn, &new)?, opens_browser })
}

/// A server `start` started, and whether to open it in the user's browser (`browser::should_open`).
#[derive(Debug)]
pub struct Started {
    pub server: db::Server,
    pub opens_browser: bool,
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
/// matches `cwd` (`spawn`), with its output in `folder`/server.log; gives the server's process id. The copy leaves out
/// the build caches the tree's `target` links lead to, which run to gigabytes: a server that builds builds its own.
fn copy_and_spawn(home: &Path, folder: &Path, command: &str, cwd: &Path) -> Result<u32, String> {
    let (source, inner) = tree_of(cwd);
    let tree = folder.join("tree");
    copy_tree(&source, &tree, &Roots { owned: std::slice::from_ref(&source), dropped: &[crate::git::caches_root(home)] })?;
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

/// Where the links in a server's copy may lead (`own_links`).
pub struct Roots<'a> {
    /// A link to something under one of these (the working tree) is replaced by a copy of what it leads to, so the
    /// server keeps running when the working tree changes or goes.
    pub owned: &'a [PathBuf],
    /// A link to something under one of these (the build caches) is deleted, so the server neither shares nor copies it.
    pub dropped: &'a [PathBuf],
}

/// Copies folder `source` to `dest` (`clone_path`) as the server's own: without `.git`, which leads back to the working
/// tree's repository, and with the links into `roots` copied or deleted (`own_links`).
pub fn copy_tree(source: &Path, dest: &Path, roots: &Roots) -> Result<(), String> {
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

/// Replaces each link under `folder` whose absolute target is under one of `roots.owned` with a copy of what it leads
/// to, and deletes each that leads under one of `roots.dropped`. Links are not followed, so a copied folder is searched
/// too.
fn own_links(folder: &Path, roots: &Roots) -> Result<(), String> {
    let entries = std::fs::read_dir(folder).map_err(|e| format!("Could not read {}: {e}", folder.display()))?;
    for path in entries.flatten().map(|e| e.path()) {
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            own_links(&path, roots)?;
            continue;
        }
        let target = meta.is_symlink().then(|| std::fs::read_link(&path).ok()).flatten();
        let Some(target) = target.filter(|t| leads_into(t, roots.owned) || leads_into(t, roots.dropped)) else { continue };
        std::fs::remove_file(&path).map_err(|e| format!("Could not delete the link {}: {e}", path.display()))?;
        if leads_into(&target, roots.dropped) {
            continue;
        }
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

/// Stops `server` and deletes its folder and database (`end`), then its row.
pub fn stop(conn: &Connection, home: &Path, server: &db::Server) -> Result<(), String> {
    end(home, server)?;
    db::delete_server(conn, server.id)
}

/// Stops `server` (`end_group`), deletes its folder and drops its database, leaving its row: what `stop` does
/// without Harness's own database, for a caller that should not hold it the seconds a server may take to end.
/// Nothing for a server on a GitHub runner, which has neither here: src-tauri/src/remote/runner stops it there.
pub fn end(home: &Path, server: &db::Server) -> Result<(), String> {
    if server.run_id.is_some() {
        return Ok(());
    }
    end_group(server.pid);
    remove_folder(home, Path::new(&server.folder))?;
    server.database.as_deref().map_or(Ok(()), preview_database::drop_database)
}

/// Sends SIGTERM to process group `pid`, waits up to `STOP_GRACE` for the group to empty, then sends SIGKILL to what
/// is left of it. The group is signalled even when its leader, the server's shell, has ended, so the processes it left
/// behind (a server that put itself in the background) end too. Nothing when the group is gone.
fn end_group(pid: u32) {
    let Ok(group) = libc::pid_t::try_from(pid) else { return };
    if group <= 0 || !group_alive(group) {
        return;
    }
    // SAFETY: kill only sends a signal.
    unsafe { libc::kill(-group, libc::SIGTERM) };
    let until = Instant::now() + STOP_GRACE;
    while group_alive(group) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    // SAFETY: as above; the group may be gone, which kill reports and nothing needs.
    unsafe { libc::kill(-group, libc::SIGKILL) };
    reap(group);
}

/// Whether process group `group` still has a process, its leader or not. Reaps the leader first if this process
/// started it (`reap`), so an ended shell left as a zombie does not count.
fn group_alive(group: libc::pid_t) -> bool {
    reap(group);
    // SAFETY: signal 0 only checks that the group exists and may be signalled.
    unsafe { libc::kill(-group, 0) == 0 }
}

/// Nothing when `errors` is empty; otherwise all of them, one per line.
fn joined(errors: Vec<String>) -> Result<(), String> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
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

/// Every user-facing server, each with whether it still runs, for the projects' rows: its process (`is_running`), or
/// on a GitHub runner what the runner last said, as long as its run is not over.
pub fn listed(conn: &Connection) -> Result<Vec<db::Server>, String> {
    let mut servers = db::user_facing_servers(conn)?;
    let runs = if servers.iter().any(|s| s.run_id.is_some()) { runs_in_progress() } else { Vec::new() };
    for s in &mut servers {
        s.running = match &s.run_id {
            Some(run) => s.running && runs.contains(run),
            None => is_running(s.pid),
        };
    }
    Ok(servers)
}

/// The ids of the GitHub runs an agent is on now.
fn runs_in_progress() -> Vec<String> {
    crate::agent::remote_agents().into_iter().filter(|(_, _, run)| !run.ended).map(|(_, _, run)| run.id).collect()
}

#[cfg(test)]
mod tests;
