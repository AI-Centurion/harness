//! The files a repository's timers live in: one workflow with their cron strings, which calls Harness's
//! claude-timer-shared.yml, and each timer's prompt beside it.

use std::collections::BTreeMap;

use serde_json::json;

use crate::db::Timer;

pub(crate) const TIMER_WORKFLOW: &str = "claude-timers.yml";
/// The folder of the prompts; github-runner/timer-prompt.js reads them there.
pub(super) const PROMPTS: &str = ".github/claude-timers";

/// The timer files of a repository. `workflow` is None when it has no timers.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TimerFiles {
    pub(crate) workflow: Option<String>,
    /// Each prompt by its file's name.
    pub(crate) prompts: BTreeMap<String, String>,
}

/// Whether `repository`'s workflow is to fire `timer`. Not while another repository still does.
fn belongs(timer: &Timer, repository: &str) -> bool {
    timer.repository.as_deref() == Some(repository) && timer.leaving_repository.is_none() && !timer.paused && !timer.removed
}

/// The timer files `repository` is to have for `timers`.
pub(crate) fn timer_files(timers: &[Timer], repository: &str) -> TimerFiles {
    let here: Vec<&Timer> = timers.iter().filter(|t| belongs(t, repository)).collect();
    if here.is_empty() {
        return TimerFiles::default();
    }
    TimerFiles { workflow: Some(workflow(&here)), prompts: here.iter().map(|t| (prompt_file(t), prompt_text(t))).collect() }
}

/// Whether `files`, on `repository`'s default branch, do what `timer` asks for.
pub(crate) fn is_as_asked(timer: &Timer, repository: &str, files: &TimerFiles) -> bool {
    let workflow = files.workflow.as_deref().unwrap_or_default();
    if !belongs(timer, repository) {
        return !workflow.contains(&format!("  {}:\n", job_id(timer)));
    }
    workflow.contains(&schedule(timer)) && workflow.contains(&job(timer)) && files.prompts.get(&prompt_file(timer)) == Some(&prompt_text(timer))
}

fn prompt_file(timer: &Timer) -> String {
    format!("{}.md", timer.id)
}

fn prompt_text(timer: &Timer) -> String {
    format!("{}\n", timer.prompt)
}

fn job_id(timer: &Timer) -> String {
    format!("timer-{}", timer.id)
}

pub(super) fn job_name(timer: i64) -> String {
    format!("Timer {timer}")
}

/// The title of the runs `cron` starts, which names the timers that share it: `Timer 1` or `Timers 1, 3`.
fn run_title(timers: &[&Timer], cron: &str) -> String {
    let ids: Vec<String> = timers.iter().filter(|t| t.cron == cron).map(|t| t.id.to_string()).collect();
    format!("Timer{} {}", if ids.len() > 1 { "s" } else { "" }, ids.join(", "))
}

/// The timers a run's title names, as `run_title` wrote it.
pub(super) fn titled_timers(title: &str) -> Vec<i64> {
    let ids = title.strip_prefix("Timers ").or_else(|| title.strip_prefix("Timer ")).unwrap_or_default();
    ids.split(", ").filter_map(|id| id.parse().ok()).collect()
}

/// A timer's line under `schedule:`, with its time zone, so its local time stays the same when the clocks change.
fn schedule(timer: &Timer) -> String {
    format!("    - cron: \"{}\"\n      timezone: \"{}\"\n", timer.cron, timer.timezone.as_deref().unwrap_or("UTC"))
}

/// A timer's job. It passes the timer's secrets as one JSON object, as claude-timer-shared.yml cannot declare names it
/// does not know, and a repository of another owner cannot pass on all its secrets.
fn job(timer: &Timer) -> String {
    let secrets = timer.secrets.iter().map(|name| format!("\"{name}\": ${{{{ toJSON(secrets.{name}) }}}}")).collect::<Vec<_>>().join(", ");
    let passed = if secrets.is_empty() { String::new() } else { format!("      TIMER_SECRETS: '{{{secrets}}}'\n") };
    format!(
        "  {}:
    name: {}
    if: github.event.schedule == '{}'
    uses: AI-Centurion/harness/.github/workflows/claude-timer-shared.yml@main
    with:
      timer: \"{}\"
    secrets:
      CLAUDE_CODE_OAUTH_TOKEN: ${{{{ secrets.CLAUDE_CODE_OAUTH_TOKEN }}}}
{passed}",
        job_id(timer),
        job_name(timer.id),
        timer.cron,
        timer.id
    )
}

fn workflow(timers: &[&Timer]) -> String {
    let mut schedules: Vec<String> = vec![];
    for line in timers.iter().map(|t| schedule(t)) {
        if !schedules.contains(&line) {
            schedules.push(line);
        }
    }
    let titles: BTreeMap<&str, String> = timers.iter().map(|t| (t.cron.as_str(), run_title(timers, &t.cron))).collect();
    let jobs: Vec<String> = timers.iter().map(|t| job(t)).collect();
    format!(
        "name: Claude timers
# The timers each cron string starts: Harness tells their runs apart by it.
run-name: ${{{{ fromJSON('{}')[github.event.schedule] }}}}

# Harness writes this file and the prompts in {PROMPTS}, and replaces them when one of its timers changes: change the
# timer in Harness instead. docs/tasks-on-github.md in AI-Centurion/harness says how the timers run.
on:
  schedule:
{}
permissions:
  actions: read
  contents: read
  issues: write

jobs:
{}",
        json!(titles),
        schedules.concat(),
        jobs.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(id: i64, cron: &str) -> Timer {
        let on = |s: &str| Some(s.to_string());
        Timer { id, cron: cron.into(), prompt: "Look".into(), repository: on("o/r"), timezone: on("Europe/Amsterdam"), ..Default::default() }
    }

    #[test]
    fn a_shared_cron_string_is_one_schedule_that_starts_both_jobs() {
        let files = timer_files(&[timer(1, "0 * * * *"), timer(2, "0 * * * *"), timer(3, "30 9 * * 1-5")], "o/r");
        let workflow = files.workflow.unwrap();
        assert_eq!(workflow.matches("- cron: \"0 * * * *\"\n      timezone: \"Europe/Amsterdam\"\n").count(), 1);
        assert_eq!(workflow.matches("if: github.event.schedule == '0 * * * *'").count(), 2);
        assert_eq!(files.prompts.keys().collect::<Vec<_>>(), ["1.md", "2.md", "3.md"]);
        assert!(workflow.contains(r#"run-name: ${{ fromJSON('{"0 * * * *":"Timers 1, 2","30 9 * * 1-5":"Timer 3"}')[github.event.schedule] }}"#));
        assert_eq!(["Timers 1, 2", "Timer 3", "Claude timers"].map(titled_timers), [vec![1, 2], vec![3], vec![]]);
        assert!(workflow.contains("issues: write") && !workflow.contains("TIMER_SECRETS"));
    }

    #[test]
    fn a_timers_secrets_are_passed_by_name_in_one_object() {
        let files = timer_files(&[Timer { secrets: vec!["A".into(), "B".into()], ..timer(1, "0 * * * *") }], "o/r");
        assert!(files.workflow.unwrap().contains(r#"      TIMER_SECRETS: '{"A": ${{ toJSON(secrets.A) }}, "B": ${{ toJSON(secrets.B) }}}'"#));
    }

    #[test]
    fn only_timers_that_are_to_run_there_are_in_the_files() {
        let elsewhere = Timer { repository: Some("o/s".into()), ..timer(1, "0 * * * *") };
        let leaving = Timer { leaving_repository: Some("o/s".into()), ..timer(1, "0 * * * *") };
        let paused = Timer { paused: true, ..timer(1, "0 * * * *") };
        let removed = Timer { removed: true, ..timer(1, "0 * * * *") };
        assert_eq!(timer_files(&[elsewhere, leaving, paused, removed], "o/r"), TimerFiles::default());
    }

    #[test]
    fn a_timer_is_as_asked_once_the_files_hold_its_last_change() {
        let on = timer(1, "0 * * * *");
        let files = timer_files(&[on.clone(), timer(11, "0 9 * * *")], "o/r");
        assert!(is_as_asked(&on, "o/r", &files));
        let changes: [fn(&mut Timer); 5] = [
            |t| t.prompt = "Look again".into(),
            |t| t.cron = "0 9 * * *".into(),
            |t| t.secrets = vec!["A".into()],
            |t| t.timezone = Some("UTC".into()),
            |t| t.paused = true,
        ];
        for change in changes {
            let mut changed = on.clone();
            change(&mut changed);
            assert!(!is_as_asked(&changed, "o/r", &files), "{changed:?}");
        }
        let without = timer_files(&[timer(11, "0 9 * * *")], "o/r");
        assert!(!is_as_asked(&on, "o/r", &without));
        assert!(is_as_asked(&Timer { removed: true, ..on.clone() }, "o/r", &without));
        assert!(is_as_asked(&Timer { removed: true, ..on }, "o/r", &TimerFiles::default()));
    }
}
