//! Records what the agents' commands cost this Mac: each finished command (harness-core command_runs.rs), looked for
//! at least every second, and once a night the disk space of the build folders (harness-core folder_sizes.rs), after
//! which it proposes the day's costly commands for GitHub (harness-core commands_for_github.rs).

use std::path::{Path, PathBuf};
use std::time::Duration;

use harness_core::command_runs::{run_files_folder, FinishedCommand, Recorder, SystemProcesses};
use harness_core::commands_for_github::{commands_to_move, propose, repository_on_github, RepositoryOnGithub};
use harness_core::folder_sizes::build_folder_sizes;
use tauri::{AppHandle, Manager};

use crate::{db, git, overnight, usage, with_db, Db};

/// The setting that holds the local date (YYYY-MM-DD) on which the build folders were last measured.
const LAST_MEASURED: &str = "folder_sizes_last_day";

pub fn start(app: AppHandle) {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    let (commands, folders) = (app.clone(), app);
    let files = run_files_folder(&home);
    std::thread::spawn(move || {
        let mut recorder = Recorder::new(files);
        loop {
            for run in recorder.look(&SystemProcesses, usage::now_ms()) {
                log_error(save(&commands.state::<Db>(), &run));
            }
            std::thread::sleep(recorder.pause());
        }
    });
    std::thread::spawn(move || loop {
        log_error(run_nightly(&folders.state::<Db>(), &home, overnight::local_now(), &repository_on_github));
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn log_error(result: Result<(), String>) {
    if let Err(e) = result {
        eprintln!("command costs: {e}");
    }
}

fn save(db: &Db, run: &FinishedCommand) -> Result<(), String> {
    let repository = git::origin_owner_name(&run.folder);
    let commit = git::run("git", &run.folder, &["rev-parse", "HEAD"]).ok();
    with_db(db, |c| db::add_command_run(c, run, repository.as_deref(), commit.as_deref().map(str::trim)))
}

/// When tonight's run is due at `now` (the local date and hour, `overnight::local_now`), measures the build folders,
/// then proposes the last day's costly commands for GitHub, looking each repository up with `on_github`
/// (`repository_on_github`).
fn run_nightly(db: &Db, home: &Path, now: Option<(String, i32)>, on_github: &dyn Fn(&str) -> Option<RepositoryOnGithub>) -> Result<(), String> {
    let Some((today, hour)) = now else { return Ok(()) };
    if !with_db(db, |c| overnight::claim_day(c, LAST_MEASURED, &today, hour, overnight::MAINTENANCE_HOUR))? {
        return Ok(());
    }
    let projects = with_db(db, |c| db::visible_projects(c, false))?;
    let checkouts: Vec<PathBuf> = projects.iter().flat_map(|p| &p.project_contexts).map(|f| PathBuf::from(&f.path)).collect();
    let sizes = build_folder_sizes(home, &checkouts);
    with_db(db, |c| db::add_folder_sizes(c, &sizes))?;
    let records = with_db(db, |c| db::command_records(c, 1))?;
    let evaluation = commands_to_move(&records, on_github);
    with_db(db, |c| propose(c, &evaluation.commands)).map(|_| ())
}

#[cfg(test)]
mod tests;
