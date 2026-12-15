//! Starting queue workers, conversations, the assistant and cloud sessions in tmux sessions, reading and typing into
//! their panes, and listing tmux sessions. No Tauri.
//!
//! This is the terminal path. An agent started as `claude -p` with stream-json (agent.rs, a `json:` handle) has no
//! screen: the functions marked "Terminal path" read or type into a pane, and are never called for one.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::accounts::Login;

/// In tests, answers every tmux call in place of a tmux server: `tmux_stdin` passes its commands as a third argument
/// after `source-file -`.
#[cfg(test)]
type FakeTmux = Box<dyn FnMut(&[&str]) -> Result<Output, String>>;
#[cfg(test)]
thread_local! {
    static FAKE_TMUX: std::cell::RefCell<Option<FakeTmux>> = const { std::cell::RefCell::new(None) };
}

/// The fake's answer to `args` when a test has set one.
#[cfg(test)]
fn fake_tmux(args: &[&str]) -> Option<Result<Output, String>> {
    FAKE_TMUX.with_borrow_mut(|f| f.as_mut().map(|f| f(args)))
}
#[cfg(not(test))]
fn fake_tmux(_: &[&str]) -> Option<Result<Output, String>> {
    None
}

fn tmux(args: &[&str]) -> Result<Output, String> {
    if let Some(out) = fake_tmux(args) {
        return out;
    }
    Command::new("tmux")
        .args(args)
        // As in terminal.rs: use the default tmux server, not the one the app may have been started in.
        .env_remove("TMUX")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => "`tmux` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })
}

/// Runs tmux commands written to its stdin (`source-file -`), for a value that must not be on a command line.
fn tmux_stdin(commands: &str) -> Result<(), String> {
    if let Some(out) = fake_tmux(&["source-file", "-", commands]) {
        return out.ok().filter(|o| o.status.success()).map(|_| ()).ok_or_else(|| "tmux refused the command.".into());
    }
    let mut child = Command::new("tmux")
        .args(["source-file", "-"])
        .env_remove("TMUX")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        // Dropped: an error could quote the command, which holds the value.
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let written = child.stdin.take().map(|mut s| s.write_all(commands.as_bytes()));
    match (written, child.wait()) {
        (Some(Ok(())), Ok(status)) if status.success() => Ok(()),
        _ => Err("tmux refused the command.".into()),
    }
}

fn tmux_ok(args: &[&str]) -> Result<(), String> {
    let out = tmux(args)?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().next().unwrap_or("tmux refused the command.").trim().to_string())
}

/// Types `text` into the tmux pane `pane` (`%<number>`) as one bracketed paste, so several lines
/// arrive as one prompt, then presses Enter. Each of `images` (saved image paths) goes first, as a paste of
/// its own followed by a space: Claude Code attaches an image only when a paste is nothing but its path.
/// It reads the file in the background, so the text and Enter wait until the screen shows an `[Image #…]` marker
/// for each image; an Enter before that submits the text alone and leaves the image in the input.
/// Changes no other tmux state: no pane is selected, resized or zoomed.
/// A `json:` agent gets one user message in its inbox instead (agent.rs).
pub fn send(pane: &str, images: &[String], text: &str) -> Result<(), String> {
    if crate::agent::is_json(pane) {
        return crate::agent::send(pane, images, text);
    }
    check_pane(pane)?;
    if !images.is_empty() {
        paste_images(pane, images)?;
    }
    if !text.is_empty() {
        paste(pane, text)?;
    }
    tmux_ok(&["send-keys", "-t", pane, "Enter"])
}

/// What starts every message Harness writes itself, so the agent and whoever reads its pane or log can tell it from one
/// the user typed. Not a colour code: Harness pastes into Claude Code's input box, where one would be stray characters.
pub const HORSE: &str = "🐴 ";

/// `send` for a message Harness writes itself (a nudge, a queue instruction): `text` goes in after `HORSE`. A message
/// typed in the app goes through `send` and has no horse.
pub fn send_auto(pane: &str, images: &[String], text: &str) -> Result<(), String> {
    send(pane, images, &format!("{HORSE}{text}"))
}

/// Pastes each of `images` into `pane`, each followed by a space, then waits until the screen shows a new
/// `[Image #…]` marker for each, or 5 s have passed.
fn paste_images(pane: &str, images: &[String]) -> Result<(), String> {
    let before = count_image_markers(pane)?;
    for path in images {
        paste(pane, path)?;
        tmux_ok(&["send-keys", "-t", pane, "-l", " "])?;
    }
    // shortcut: counts markers on the visible screen and sends anyway after 5 s, so a marker scrolled off the
    // screen meanwhile only delays the send; read the input box itself if that delay shows up.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while count_image_markers(pane)? < before + images.len() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(())
}

/// How many `[Image #…]` markers `pane`'s screen shows.
fn count_image_markers(pane: &str) -> Result<usize, String> {
    screen_lines(pane).map(|l| l.iter().map(|l| l.matches("[Image #").count()).sum())
}

/// Presses Escape in the tmux pane `pane`, which stops the task Claude Code is running there.
/// Changes no other tmux state.
/// A `json:` agent gets an `interrupt` control request instead.
pub fn interrupt(pane: &str) -> Result<(), String> {
    if crate::agent::is_json(pane) {
        return crate::agent::interrupt(pane);
    }
    check_pane(pane)?;
    tmux_ok(&["send-keys", "-t", pane, "Escape"])
}

/// One question's answer from the page: the chosen options' numbers (from 1), or for a single-choice question the
/// number of its "Type something." line with `text`.
#[derive(serde::Deserialize)]
pub struct Answer {
    pub(crate) picks: Vec<u8>,
    #[serde(default)]
    pub(crate) text: Option<String>,
    #[serde(default)]
    pub(crate) multi: bool,
    /// For a dialog read from the screen (`sessions::Asked::screen`): the pick is reached with Down or Up and pressed with Enter.
    #[serde(default)]
    screen: bool,
}

/// Answers the AskUserQuestion prompt showing in `pane` with `answers`, one per question in order, by pressing keys as
/// a person would: a number picks a single choice and moves on, or toggles a multiple choice, which Right then leaves;
/// after the last, "1" presses "Submit answers" on the review screen, shown unless the prompt had one single choice.
/// shortcut: assumes the prompt still shows the question the page read, with the first choice focused, as nobody has
/// typed into it; read the screen before each key if answers start landing on the wrong question.
pub fn answer(pane: &str, answers: &[Answer]) -> Result<(), String> {
    if !prompting(pane)? {
        return Err("The question is no longer showing in its terminal.".into());
    }
    if answers.is_empty() || answers.iter().any(|a| a.picks.is_empty() || !a.multi && a.picks.len() > 1 || a.picks.iter().any(|n| !(1..=9).contains(n))) {
        return Err("Pick an answer for every question.".into());
    }
    // Claude Code reads keys as they arrive; keys sent in one go can land before the next question is drawn.
    let key = |k: &str, literal: bool| -> Result<(), String> {
        let args: &[&str] = if literal { &["send-keys", "-t", pane, "-l", k] } else { &["send-keys", "-t", pane, k] };
        tmux_ok(args)?;
        std::thread::sleep(std::time::Duration::from_millis(250));
        Ok(())
    };
    if answers[0].screen {
        let gone = || "The question is no longer showing in its terminal.".to_string();
        let (_, choices, at) = dialog(&screen_lines(pane)?).ok_or_else(gone)?;
        let to = usize::from(answers[0].picks[0]) - 1;
        if answers.len() > 1 || to >= choices.len() {
            return Err(gone());
        }
        for _ in 0..to.abs_diff(at) {
            key(if to > at { "Down" } else { "Up" }, false)?;
        }
        return key("Enter", false);
    }
    for a in answers {
        for n in &a.picks {
            key(&n.to_string(), true)?;
        }
        if a.multi {
            key("Right", false)?;
        } else if let Some(text) = a.text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            // Enter would end the answer early, so a line break becomes a space.
            key(&text.replace(['\n', '\r'], " "), true)?;
            key("Enter", false)?;
        }
    }
    if answers.len() > 1 || answers[0].multi {
        key("1", true)?;
    }
    Ok(())
}

fn paste(pane: &str, text: &str) -> Result<(), String> {
    let buffer = "harness-send";
    tmux_ok(&["set-buffer", "-b", buffer, "--", text])?;
    // -d deletes the buffer once pasted; -p pastes it bracketed.
    tmux_ok(&["paste-buffer", "-p", "-d", "-b", buffer, "-t", pane])
}

fn check_pane(pane: &str) -> Result<(), String> {
    if !pane.strip_prefix('%').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err("This session is not running in tmux.".into());
    }
    Ok(())
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// Whether the tmux pane `pane` (`%<number>`) shows one of Claude Code's choice prompts, a question or a
/// permission prompt, where typed text and Enter would answer it. An error when the pane is gone.
/// shortcut: read from the screen: a selected choice (`❯ `, numbered or not, with no rule line below it, as the input box has) with "Esc to cancel" or "Esc to exit" in
/// the last 4 lines, or a selected numbered choice and a "Do you want to" line; a prompt Claude Code rewords is missed and the message is sent at once.
pub fn prompting(pane: &str) -> Result<bool, String> {
    screen_lines(pane).map(|l| prompting_lines(&l))
}

/// `prompting` for the screen's non-empty lines, trimmed.
fn prompting_lines(lines: &[String]) -> bool {
    footer(lines).is_some_and(|end| {
        // The input box's `❯` line sits above a rule line; a dialog's selected choice has none below it.
        lines[..end].iter().rposition(|l| l.starts_with('❯'))
            .is_some_and(|at| lines[at].starts_with("❯ ") && !lines[at..end].iter().any(|l| l.chars().all(|c| c == '─' || c == '━')))
    })
        || choice(lines) && lines.iter().any(|l| l.starts_with("Do you want to"))
}

/// The index of a dialog's footer in the last 4 lines: Claude Code ends a dialog with "Esc to cancel" or "Esc to exit",
/// depending on the dialog and its version.
fn footer(lines: &[String]) -> Option<usize> {
    let from = lines.len().saturating_sub(4);
    lines[from..].iter().position(|l| l.contains("Esc to cancel") || l.contains("Esc to exit")).map(|i| from + i)
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The dialog showing in `pane` (see `prompting`), as `dialog` reads it; None when there is none.
pub fn screen_dialog(pane: &str) -> Result<Option<(String, Vec<String>, usize)>, String> {
    screen_lines(pane).map(|l| dialog(&l))
}

/// The dialog `prompting_lines` finds in `lines`: its text (the lines above its choices, below the last rule line),
/// its choices' labels, without their numbers, and the selected choice's index.
/// shortcut: unnumbered choices are taken to start at the selected one, as they do until someone presses Down or Up in
/// the terminal; a choice above it is read as text then.
fn dialog(lines: &[String]) -> Option<(String, Vec<String>, usize)> {
    if !prompting_lines(lines) {
        return None;
    }
    let end = footer(lines).unwrap_or(lines.len());
    let at = lines[..end].iter().rposition(|l| l.starts_with('❯'))?;
    let label = |l: &str| l.trim_start_matches('❯').trim_start().to_string();
    let number = |l: &str| {
        let (n, rest) = label(l).split_once(". ").map(|(n, r)| (n.to_string(), r.to_string()))?;
        n.parse::<u8>().ok().map(|n| (n, rest))
    };
    let (first, choices, selected) = match number(&lines[at]) {
        Some((n, _)) => {
            let first = lines[..=at].iter().rposition(|l| number(l).is_some_and(|(n, _)| n == 1))?;
            let choices: Vec<String> = lines[first..end].iter().filter_map(|l| number(l)).map(|(_, r)| r).collect();
            (first, choices, usize::from(n).checked_sub(1)?)
        }
        None => (at, lines[at..end].iter().map(|l| label(l)).collect(), 0),
    };
    let start = lines[..first].iter().rposition(|l| l.chars().all(|c| "─━╭╮╰╯│ ".contains(c))).map_or(0, |i| i + 1);
    Some((lines[start..first].join("\n"), choices, selected))
}

/// Marks the two pools of working trees (git.rs `worker_pool`, `conversation_pool`), where the rules put every working tree, as trusted in Claude Code's config
/// (`$CLAUDE_CONFIG_DIR/.claude.json`, else `~/.claude.json`), so a session given a new tree with `--add-dir` does not
/// stop on Claude Code's folder trust dialog: Claude Code takes trust from the nearest trusted parent of a folder
/// outside a repository, as a new tree's folder is until the agent adds the tree. Every account shares that config.
// shortcut: read, change and rename while Claude Code may be writing the same file; a write it makes in between is
// lost. Done once, as later starts find the key set; make it a lock if Claude Code ever publishes one.
pub fn trust_worktrees(home: &Path) -> Result<(), String> {
    let file = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home.into()).join(".claude.json");
    let config = match std::fs::read(&file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display()))?,
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::json!({}),
        Err(e) => return Err(e.to_string()),
    };
    let mut changed = None;
    for root in [crate::git::worker_pool(home), crate::git::conversation_pool(home)] {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        changed = trusted(changed.clone().unwrap_or_else(|| config.clone()), &root.to_string_lossy()).or(changed);
    }
    let Some(config) = changed else { return Ok(()) };
    let temp = file.with_extension("json.harness");
    let mut f = std::fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut f, 0o600);
    f.write(true).create(true).truncate(true).open(&temp)
        .and_then(|mut f| f.write_all(serde_json::to_string_pretty(&config).unwrap_or_default().as_bytes()))
        .and_then(|_| std::fs::rename(&temp, &file))
        .map_err(|e| e.to_string())
}

/// `config` with `projects[dir].hasTrustDialogAccepted` set, keeping every other key; None when it is set already.
fn trusted(mut config: serde_json::Value, dir: &str) -> Option<serde_json::Value> {
    let projects = config.as_object_mut()?.entry("projects").or_insert_with(|| serde_json::json!({}));
    let project = projects.as_object_mut()?.entry(dir).or_insert_with(|| serde_json::json!({}));
    if project.get("hasTrustDialogAccepted") == Some(&serde_json::Value::Bool(true)) {
        return None;
    }
    project.as_object_mut()?.insert("hasTrustDialogAccepted".into(), true.into());
    Some(config)
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// Whether the pane shows any selected numbered choice (`❯ 1.`): stricter than `prompting`, for the assistant, whose
/// terminal is hidden, so Claude Code's first-start prompts (trusting the folder, signing in) count too.
pub fn choosing(pane: &str) -> Result<bool, String> {
    screen_lines(pane).map(|l| choice(&l))
}

/// Whether the screen's lines have a selected numbered choice.
fn choice(lines: &[String]) -> bool {
    lines.iter().any(|l| {
        l.strip_prefix('❯')
            .and_then(|r| r.trim_start().split_once('.'))
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The shell command a Claude Code pane shows running, cut to what fits on its screen line.
pub fn running_command(pane: &str) -> Option<String> {
    running(&screen_lines(pane).ok()?)
}

/// The `⎿  $ <command>` line of the call just above the line Claude Code shows while busy (`✶ Burrowing… (6m 51s · …)`).
/// A finished call collapses to "Ran 1 shell command", so a `$` line there is running.
/// shortcut: relies on Claude Code's screen layout; finds nothing if it changes, and the log waits for the transcript.
fn running(lines: &[String]) -> Option<String> {
    let busy = lines.iter().rposition(|l| {
        l.split_once(' ').is_some_and(|(g, rest)| g.chars().count() == 1 && !g.starts_with(char::is_alphanumeric) && rest.contains("… ("))
    })?;
    // A long command wraps onto lines below its `⎿` line; stop at the call's own `⏺` line.
    let command = lines[..busy].iter().rev().take(6).take_while(|l| !l.starts_with('⏺')).find_map(|l| l.strip_prefix('⎿'))?;
    Some(command.trim_start().strip_prefix("$ ")?.trim().to_string())
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The non-empty lines of the pane's screen, trimmed.
pub fn screen_lines(pane: &str) -> Result<Vec<String>, String> {
    check_pane(pane)?;
    let out = tmux(&["capture-pane", "-p", "-t", pane])?;
    if !out.status.success() {
        return Err("The terminal has closed.".into());
    }
    let screen = String::from_utf8_lossy(&out.stdout);
    Ok(screen.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

/// The `session_…` ID if `text` is `session_<letters and digits>` or `https://claude.ai/code/` and that,
/// optionally followed by `/`, `?` or `#` and anything after; None for anything else.
pub fn cloud_session_id(text: &str) -> Option<&str> {
    let id = match text.strip_prefix("https://claude.ai/code/") {
        Some(rest) => &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())],
        None => text,
    };
    let chars = id.strip_prefix("session_")?;
    (!chars.is_empty() && chars.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(id)
}

/// The `owner/name` and the line, if the tmux session `name`'s pane shows the line `claude --teleport`
/// prints when run outside a checkout of the session's repository:
/// `Run claude --teleport <id> from a checkout of <owner>/<name>.` An error when the session is gone.
pub fn teleport_repo(name: &str) -> Result<Option<(String, String)>, String> {
    // -J joins lines the pane's width wrapped, so the line is whole however narrow the pane.
    let out = tmux(&["capture-pane", "-p", "-J", "-t", &format!("={name}:")])?;
    if !out.status.success() {
        return Err("The session has ended.".into());
    }
    // While Claude runs (`claude*`, as the user's tmux config matches it) the line may be conversation text; the CLI exits after printing it.
    let cmd = tmux(&["display-message", "-p", "-t", &format!("={name}:"), "#{pane_current_command}"])?;
    if String::from_utf8_lossy(&cmd.stdout).trim().starts_with("claude") {
        return Ok(None);
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
        let l = l.trim();
        let repo = l.strip_prefix("Run claude --teleport ")?.split_once(" from a checkout of ")?.1.strip_suffix('.')?;
        // Goes to `gh repo clone` as an argument, so only owner/name of the characters GitHub allows.
        crate::git::repo_name(repo).ok()?;
        Some((repo.to_string(), l.to_string()))
    }))
}

/// Ends the tmux session `name`; one already gone is not an error.
pub fn kill(name: &str) {
    let _ = tmux(&["kill-session", "-t", &format!("={name}")]);
}

/// Closes the tmux pane `pane` (`%<number>`), which ends the program in it at once; nothing is typed into it.
/// A `json:` agent's process group is ended instead.
pub fn kill_pane(pane: &str) -> Result<(), String> {
    if crate::agent::is_json(pane) {
        return crate::agent::stop(pane);
    }
    check_pane(pane)?;
    tmux_ok(&["kill-pane", "-t", pane])
}

/// Makes tmux pane `pane` (`%<number>`) the current pane of its window, and that window the current one of its
/// session, so a terminal attached to the session shows it. Returns the session's name.
pub fn show_pane(pane: &str) -> Result<String, String> {
    if crate::agent::is_json(pane) {
        return Err("This agent runs without a terminal.".into());
    }
    check_pane(pane)?;
    tmux_ok(&["select-window", "-t", pane])?;
    tmux_ok(&["select-pane", "-t", pane])?;
    pane_session(pane).ok_or_else(|| "That agent's tmux pane is gone.".to_string())
}

/// The name of the tmux session holding pane `pane` (`%<number>`); None when the pane is gone.
pub fn pane_session(pane: &str) -> Option<String> {
    let out = tmux(&["display-message", "-p", "-t", pane, "#{session_name}"]).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| out.status.success() && !s.is_empty())
}

/// Names of every tmux session of this build (a debug build's all start `harness-dev-`, see `start_worker`); none when
/// tmux is missing or no tmux server is running.
pub fn sessions() -> Vec<String> {
    match tmux(&["list-sessions", "-F", "#{session_name}"]) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| s.starts_with("harness-dev-") == cfg!(debug_assertions))
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// The `claude --model` aliases the app may pass; nothing else is ever typed after `--model`.
pub const MODELS: &[&str] = &["fable", "opus", "sonnet", "haiku"];

/// Added after the rules (and any project instructions) when a project's toggle is on Production.
pub const PRODUCTION_RULES: &str = crate::prompts::text(include_str!("../../prompts/production.md"));

/// The rules a fresh install gives every queue worker and conversation, until the user saves their own. queue.rs adds
/// its own rules for each (branch, pull request, report), so these hold only what the user may want to change.
pub const DEFAULT_RULES: &str = crate::prompts::text(include_str!("../../prompts/default-rules.md"));

/// How to get a secret from the user (see secrets.rs), with this app's own path as the command. Added to every queue
/// worker's and conversation's rules, also when the user saved rules of their own.
pub fn secrets_rules() -> String {
    crate::prompts::fill(crate::prompts::text(include_str!("../../prompts/secrets.md")), &[("harness", &crate::prompts::harness())])
}

/// Writes `rules` to `file` in `dir`, replacing it, and returns its path; None when `rules` is
/// empty, so no file is passed to Claude Code.
pub fn write_rules(dir: &Path, file: &str, rules: &str) -> Result<Option<PathBuf>, String> {
    if rules.trim().is_empty() {
        return Ok(None);
    }
    let path = dir.join(file);
    std::fs::write(&path, rules).map_err(|e| format!("Could not save the rules file: {e}"))?;
    Ok(Some(path))
}

/// Quotes `s` as one word for a POSIX shell: inside single quotes, each `'` becomes `'\''`.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// A title as it appears in a queue worker's branch name: lowercased, each run of other
/// characters than letters and digits turned into one `-`, no `-` at either end; `project` if
/// nothing is left.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    match s.trim_matches('-') {
        "" => "project".into(),
        t => t.to_string(),
    }
}

/// Claude Code compacts a conversation once its context reaches this many tokens (`CLAUDE_CODE_AUTO_COMPACT_WINDOW`,
/// which beats the user's settings and `--autocompact`).
pub(crate) const AUTO_COMPACT_WINDOW: &str = "150000";
/// Above this many tokens Claude Code compacts a conversation left idle for about an hour, before its prompt cache
/// expires, so the next message does not re-send the whole context (`CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS`; 100000 is
/// the lowest it takes).
pub(crate) const IDLE_COMPACT_MIN_TOKENS: &str = "100000";

/// Sets the session's own environment (never the global one, so other sessions do not get it): `HARNESS_ACCOUNT`, the
/// compaction thresholds above, and the variables that sign in to `login`'s account. A variable the login unsets is
/// marked with `-r`, so the session's next pane starts without it even when tmux's global environment has it.
/// Sent on tmux's stdin, so the token or key is never on a command line. accounts.rs allows no `'` in a name, token
/// or key.
fn set_account(session: &str, login: &Login) -> Result<(), String> {
    let account = &login.account;
    let mut commands = format!("set-environment -t '={session}' HARNESS_ACCOUNT '{account}'\n");
    commands += &format!("set-environment -t '={session}' CLAUDE_CODE_AUTO_COMPACT_WINDOW {AUTO_COMPACT_WINDOW}\n");
    commands += &format!("set-environment -t '={session}' CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS {IDLE_COMPACT_MIN_TOKENS}\n");
    for (name, value) in &login.env {
        commands += &match value {
            Some(v) => format!("set-environment -t '={session}' {name} '{v}'\n"),
            None => format!("set-environment -r -t '={session}' {name}\n"),
        };
    }
    tmux_stdin(&commands).map_err(|e| format!("Could not give the session the account: {e}"))
}

/// The account the session's next pane starts on, as `set_account` left it; None for a session started without one.
pub fn account(session: &str) -> Option<String> {
    let out = tmux(&["show-environment", "-t", &format!("={session}"), "HARNESS_ACCOUNT"]).ok()?;
    let line = String::from_utf8_lossy(&out.stdout);
    Some(line.trim().strip_prefix("HARNESS_ACCOUNT=")?.to_string()).filter(|_| out.status.success())
}

/// The session's first pane: its lowest pane id, as tmux ids only grow.
fn lowest_pane(session: &str) -> Result<String, String> {
    let out = tmux(&["list-panes", "-s", "-t", &format!("={session}"), "-F", "#{pane_id}"])?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|p| Some((p.strip_prefix('%')?.parse::<u64>().ok()?, p.to_string())))
        .min()
        .map(|(_, p)| p)
        .ok_or_else(|| format!("The tmux session {session} has ended.").into())
}

/// The shell tmux starts in a new pane.
fn default_shell() -> String {
    tmux(&["show-options", "-gv", "default-shell"])
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into())
}

/// The arguments for `respawn-pane` or `new-session` that run `command` in `shell` as an interactive login shell, so
/// it finds what the user's shell setup puts on the PATH, then leave that shell open in the pane once `command` ends.
/// Typing the command into a fresh shell instead loses it: keys that arrive before the shell reads them go through the
/// terminal's line buffer, which on macOS drops everything past 1024 bytes.
fn pane_command(shell: &str, command: &str) -> Vec<String> {
    let rest = format!("{command}; exec {} -l", shell_quote(shell));
    [shell, "-l", "-i", "-c", &rest].map(String::from).to_vec()
}

/// Creates a detached tmux session in `folder`, named `harness-cloud-<folder name>` with a number added if that name
/// is taken, signed in with `login`, and returns its name. It runs `claude --teleport <session ID>` when `text` is an existing
/// cloud session's ID or claude.ai/code link (see `cloud_session_id`), else `claude --cloud <text>`, which starts a
/// new cloud session on that task.
pub fn start_cloud(folder: &str, text: &str, login: &Login) -> Result<String, String> {
    let command = build_cloud_command(text)?;
    let path = Path::new(folder);
    if !path.is_dir() {
        return Err("This folder no longer exists.".into());
    }
    let base = name_cloud_session(path);
    for i in 1..100 {
        let name = if i == 1 { base.clone() } else { format!("{base}-{i}") };
        // new-session refuses a taken name, so an existing session is never touched.
        let out = tmux(&["new-session", "-d", "-s", &name, "-c", folder])?;
        if out.status.success() {
            return run_in_cloud_session(&name, login, &command).map(|_| name);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        if !err.contains("duplicate session") {
            return Err(err.lines().next().unwrap_or("tmux could not start a session.").trim().to_string());
        }
    }
    Err(format!("tmux sessions {base} to {base}-99 all exist already."))
}

/// The `claude` command `start_cloud` runs for `text`: `--teleport` for a cloud session's ID or link, else `--cloud`
/// with `text` as the task. An error for empty text or text starting with `-`.
fn build_cloud_command(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Paste a cloud session's address, or type a task to start a new one.".into());
    }
    // `--cloud` takes an optional value, so text starting with `-` would be read as an option.
    if text.starts_with('-') {
        return Err("The text cannot start with \"-\".".into());
    }
    Ok(match cloud_session_id(text) {
        // `claude --cloud <id>` needs an account switch to attach; teleport resumes it here instead.
        Some(id) => format!("claude --teleport {}", shell_quote(id)),
        None => format!("claude --cloud {}", shell_quote(text)),
    })
}

/// `harness-cloud-<folder name>`, with every character but letters, digits, `-` and `_` turned into `-`.
fn name_cloud_session(folder: &Path) -> String {
    // tmux reads `.` and `:` in a target as window and pane separators.
    format!("{PREFIX}cloud-{}", folder.file_name().unwrap_or_default().to_string_lossy())
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect()
}

/// Gives the new tmux session `name` the account, then runs `command` in its pane, leaving a shell after it; ends the
/// session if either fails.
fn run_in_cloud_session(name: &str, login: &Login, command: &str) -> Result<(), String> {
    // The pane's shell started before the environment was set, so it is started again, running the command.
    let target = format!("={name}:");
    let respawn = [vec!["respawn-pane".into(), "-k".into(), "-t".into(), target], pane_command(&default_shell(), command)].concat();
    set_account(name, login)
        .and_then(|_| tmux_ok(&respawn.iter().map(String::as_str).collect::<Vec<_>>()))
        .inspect_err(|_| kill(name))
}

/// Starts a queue worker (queue.rs): `command` in a new detached session `name` in `folder`, signed in with `login`, and
/// returns its pane id. Unlike a cloud session's, no shell is left in the pane, so it closes when `claude` ends.
pub fn start_worker(name: &str, folder: &str, login: &Login, command: &str) -> Result<String, String> {
    // A debug build's workers get its prefix, so their names never meet the installed app's `queue-item-<id>`.
    let name = &if cfg!(debug_assertions) { format!("{PREFIX}{name}") } else { name.to_string() };
    tmux_ok(&["new-session", "-d", "-s", name, "-c", folder])?;
    let target = format!("={name}:");
    let shell = default_shell();
    let run = || -> Result<String, String> {
        // The pane's shell started before the environment was set, so it is started again, running the command.
        set_account(name, login)?;
        tmux_ok(&["respawn-pane", "-k", "-t", &target, &shell, "-l", "-i", "-c", command])?;
        let out = tmux(&["display-message", "-p", "-t", &target, "#{pane_id}"])?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|p| out.status.success() && p.starts_with('%')).ok_or_else(|| "The worker ended as it started.".to_string())
    };
    run().inspect_err(|_| kill(name))
}

/// Runs `command` afresh in a queue worker's pane `pane` of tmux session `session`, signed in with `login`, as `start_worker`
/// does: -k ends the Claude running there, and the new shell gets the session's environment as just set.
pub fn restart(session: &str, pane: &str, login: &Login, command: &str) -> Result<(), String> {
    check_pane(pane)?;
    set_account(session, login)?;
    tmux_ok(&["respawn-pane", "-k", "-t", pane, &default_shell(), "-l", "-i", "-c", command])
}

#[cfg(debug_assertions)]
macro_rules! prefix {
    () => {
        "harness-dev-"
    };
}
#[cfg(not(debug_assertions))]
macro_rules! prefix {
    () => {
        "harness-"
    };
}
/// The start of this build's tmux session names; a debug build's differs, so it never lists or takes the installed
/// app's sessions.
pub const PREFIX: &str = prefix!();
/// The assistant's tmux session (see `assistant`).
pub const ASSISTANT: &str = concat!(prefix!(), "assistant");
/// The session option holding the app start (`tools::Tools::start`) the assistant's Claude was started under.
const ASSISTANT_START: &str = "@harness-assistant-start";

/// Starts the assistant's tmux session in `folder`, on the main login, running `command` in it, or finds it running.
/// One left from an earlier app start holds an old port and token for the tool server, so Claude is started again in
/// its pane with `--continue`.
pub fn assistant(folder: &str, start: &str, command: &str) -> Result<(), String> {
    if sessions().iter().any(|s| s == ASSISTANT) {
        if assistant_started_under(start)? {
            return Ok(());
        }
        set_account(ASSISTANT, &Login::main())?;
        // -k ends the old Claude; the new shell gets the session's environment as just set.
        respawn_assistant(&format!("{command} --continue"))?;
    } else {
        tmux_ok(&["new-session", "-d", "-s", ASSISTANT, "-c", folder])?;
        // The pane's shell started before the environment was set, so it is started again, running the command.
        set_account(ASSISTANT, &Login::main()).and_then(|_| respawn_assistant(command)).inspect_err(|_| kill(ASSISTANT))?;
    }
    tmux_ok(&["set-option", "-t", &format!("={ASSISTANT}:"), ASSISTANT_START, start])
}

/// Whether the running assistant's Claude was started under the app start `start`; an error for a session of its
/// name that Harness did not start.
fn assistant_started_under(start: &str) -> Result<bool, String> {
    let out = tmux(&["show-options", "-qv", "-t", &format!("={ASSISTANT}:"), ASSISTANT_START])?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        s if s == start => Ok(true),
        "" => Err(format!("A tmux session named {ASSISTANT}, not started by Harness, is in the way. End it, then try again.")),
        _ => Ok(false),
    }
}

/// Runs `command` afresh in the assistant's first pane, leaving a shell after it; -k ends what ran there.
fn respawn_assistant(command: &str) -> Result<(), String> {
    let args = [vec!["respawn-pane".into(), "-k".into(), "-t".into(), lowest_pane(ASSISTANT)?], pane_command(&default_shell(), command)].concat();
    tmux_ok(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[cfg(test)]
mod tests;
