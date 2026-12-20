//! Fires project timers (db/timers.rs): about once a minute, each due timer (harness_core::timers `due_timers`)
//! records a run and starts a conversation in its project with its prompt, told how to report what it finds. The
//! conversation ends once its agent answers (run_end.rs).

use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::{db, queue, with_db, Db};

mod run_end;
pub use run_end::*;

/// Looks for due timers every minute, and fires each.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = tick(&app) {
            eprintln!("timers: {e}");
        }
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn tick(app: &AppHandle) -> Result<(), String> {
    let due = with_db(&app.state::<Db>(), harness_core::timers::due_timers)?;
    for timer in due {
        if let Err(e) = fire(app, &timer) {
            eprintln!("timers: timer {}: {e}", timer.id);
        }
    }
    Ok(())
}

/// Records a run of `timer` and starts its conversation. The run is recorded first, so a conversation that fails to
/// start is not tried again until the timer's next time.
fn fire(app: &AppHandle, timer: &db::Timer) -> Result<(), String> {
    let db = app.state::<Db>();
    let run = with_db(&db, |c| db::record_timer_run(c, timer.id))?;
    let item = queue::start_conversation(app, &timer.project, &prompt(timer, run), &[], None, None)?;
    with_db(&db, |c| db::set_run_item(c, run, item.id))
}

/// The words that open a run's answer when Will should look at it; the timer pane marks that run (timers.ts).
const ATTENTION: &str = "NEEDS ATTENTION";

/// What a run's conversation is sent: the timer's prompt, then which run it is, how to report each issue, and how to
/// flag an answer Will should look at.
fn prompt(timer: &db::Timer, run: i64) -> String {
    format!(
        "{}\n\n---\nThis is run {run} of Harness timer {}, which fires on `{}`. Report each issue you find with \
`harness-command timer finding <file>`: write one issue to a file and run it once per issue. Record nothing when you find none. \
When Will should look at what you found, start your answer with `{ATTENTION}`. Harness ends this conversation once you answer.",
        timer.prompt.trim(),
        timer.id,
        timer.cron
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_runs_prompt_is_the_timers_prompt_then_how_to_report_findings_and_flag_attention() {
        let timer = db::Timer { id: 3, cron: "0 * * * *".into(), prompt: "Read the logs.\n".into(), ..Default::default() };
        let text = prompt(&timer, 12);
        assert!(text.starts_with("Read the logs.\n\n---\nThis is run 12 of Harness timer 3, which fires on `0 * * * *`."));
        assert!(text.contains("`harness-command timer finding <file>`"));
        assert!(text.contains("start your answer with `NEEDS ATTENTION`"));
    }
}
