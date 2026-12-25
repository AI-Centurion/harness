//! Which of the listed processes are ended, on every system: the list is a stand-in, the processes are real.

use std::cell::RefCell;

use super::*;
use crate::command_runs::{ProcessEntry, ProcessUsage, Processes};
use crate::servers::leftover_processes::end_leftover_processes;

const LAUNCHD: i32 = 1;

/// Each process's id, its parent's id and the folder it runs in.
struct ListedProcesses(Vec<(u32, i32, Option<PathBuf>)>);

impl Processes for ListedProcesses {
    fn list(&self) -> Vec<ProcessEntry> {
        self.0.iter().map(|&(id, parent, _)| ProcessEntry { id: id as i32, parent, name: "sleep".into() }).collect()
    }

    fn program(&self, _id: i32) -> Option<PathBuf> {
        None
    }

    fn arguments(&self, _id: i32) -> Option<String> {
        None
    }

    fn usage(&self, _id: i32) -> Option<ProcessUsage> {
        None
    }

    fn current_folder(&self, id: i32) -> Option<PathBuf> {
        self.0.iter().find(|p| p.0 as i32 == id)?.2.clone()
    }
}

/// Starts `script` in `home` as the leader of its own process group; gives its id.
fn start_group(home: &Path, script: &str) -> u32 {
    spawn(script, home, File::create(home.join("log")).unwrap()).unwrap()
}

/// Starts a shell in `home` that puts a `sleep` in the background and then runs `rest`; gives the ids of the shell and
/// the `sleep`.
fn start_with_child(home: &Path, rest: &str) -> (u32, u32) {
    let id_file = home.join("child");
    let shell = start_group(home, &format!("sleep 30 & echo $! > child.new; mv child.new child; {rest}"));
    let until = Instant::now() + Duration::from_secs(5);
    while !id_file.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    (shell, std::fs::read_to_string(id_file).unwrap().trim().parse().unwrap())
}

#[test]
fn only_a_child_of_launchd_in_an_abandoned_server_folder_ends() {
    let home = scratch("listed-folders");
    let root = servers_root(&home);
    let start = || start_group(&home, "exec sleep 30");
    let [in_folder, deep_inside] = [start(), start()];
    let kept = [
        (LAUNCHD, Some(root.join("p/owned"))),
        (LAUNCHD, Some(root.join("p"))),
        (LAUNCHD, Some(root.clone())),
        (LAUNCHD, Some(home.join("p/gone"))),
        (LAUNCHD, None),
        (2, Some(root.join("p/child-of-another"))),
    ]
    .map(|(parent, folder)| (start(), parent, folder));
    let mut listed = vec![(in_folder, LAUNCHD, Some(root.join("p/gone"))), (deep_inside, LAUNCHD, Some(root.join("q/gone/tree/web")))];
    listed.extend(kept.clone());

    let asked = RefCell::new(Vec::new());
    end_leftover_processes(&ListedProcesses(listed), &root, |folder| {
        asked.borrow_mut().push(folder.to_path_buf());
        folder != root.join("p/owned")
    });

    assert_eq!(asked.into_inner(), [root.join("p/gone"), root.join("q/gone"), root.join("p/owned")]);
    assert!(!is_running(in_folder) && !is_running(deep_inside));
    for (id, _, folder) in kept {
        assert!(is_running(id), "{folder:?}");
        end_group(id);
    }
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn a_group_ends_through_its_child_only_once_its_leader_has_ended() {
    for (rest, ends) in [("exit", true), ("wait", false)] {
        let home = scratch(&format!("listed-leader-{rest}"));
        let root = servers_root(&home);
        let (shell, child) = start_with_child(&home, rest);
        if rest == "exit" {
            wait_to_end(shell);
        }

        end_leftover_processes(&ListedProcesses(vec![(child, LAUNCHD, Some(root.join("p/gone")))]), &root, |_| true);

        assert_eq!(group_alive(shell as libc::pid_t), !ends, "{rest}");
        end_group(shell);
        std::fs::remove_dir_all(&home).unwrap();
    }
}

#[test]
fn a_process_that_ended_since_it_was_listed_is_passed_over() {
    let home = scratch("listed-ended");
    let root = servers_root(&home);
    let ended = start_group(&home, "exit");
    wait_to_end(ended);
    let running = start_group(&home, "exec sleep 30");
    let listed = [ended, running].map(|id| (id, LAUNCHD, Some(root.join("p/gone"))));

    end_leftover_processes(&ListedProcesses(listed.to_vec()), &root, |_| true);

    assert!(!is_running(running));
    std::fs::remove_dir_all(&home).unwrap();
}
