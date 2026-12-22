//! Typing into a pane: prompts, images, answers and interrupts. Terminal path.

use super::*;
use std::time::{Duration, Instant};

/// How long `send` waits for the markers of the images it pasted.
const IMAGE_MARKER_WAIT: Duration = Duration::from_secs(5);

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
        paste_images(pane, images, IMAGE_MARKER_WAIT)?;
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
/// `[Image #…]` marker for each, or `marker_wait` has passed.
pub(super) fn paste_images(
    pane: &str,
    images: &[String],
    marker_wait: Duration,
) -> Result<(), String> {
    let before = count_image_markers(pane)?;
    for path in images {
        paste(pane, path)?;
        tmux_ok(&["send-keys", "-t", pane, "-l", " "])?;
    }
    // shortcut: counts markers on the visible screen and sends anyway after `marker_wait`, so a marker scrolled off
    // the screen meanwhile only delays the send; read the input box itself if that delay shows up.
    let until = Instant::now() + marker_wait;
    while count_image_markers(pane)? < before + images.len() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

/// How many `[Image #…]` markers `pane`'s screen shows.
pub(super) fn count_image_markers(pane: &str) -> Result<usize, String> {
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
    pub picks: Vec<u8>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub multi: bool,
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
    if answers.is_empty()
        || answers.iter().any(|a| {
            a.picks.is_empty()
                || !a.multi && a.picks.len() > 1
                || a.picks.iter().any(|n| !(1..=9).contains(n))
        })
    {
        return Err("Pick an answer for every question.".into());
    }
    // Claude Code reads keys as they arrive; keys sent in one go can land before the next question is drawn.
    let key = |k: &str, literal: bool| -> Result<(), String> {
        let args: &[&str] = if literal {
            &["send-keys", "-t", pane, "-l", k]
        } else {
            &["send-keys", "-t", pane, k]
        };
        tmux_ok(args)?;
        std::thread::sleep(Duration::from_millis(250));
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

pub(super) fn paste(pane: &str, text: &str) -> Result<(), String> {
    let buffer = "harness-send";
    tmux_ok(&["set-buffer", "-b", buffer, "--", text])?;
    // -d deletes the buffer once pasted; -p pastes it bracketed.
    tmux_ok(&["paste-buffer", "-p", "-d", "-b", buffer, "-t", pane])
}

pub(super) fn check_pane(pane: &str) -> Result<(), String> {
    if !pane
        .strip_prefix('%')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("This session is not running in tmux.".into());
    }
    Ok(())
}
