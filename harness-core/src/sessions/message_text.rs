//! A user message's text as the log shows it.

use super::*;

/// How Claude Code names a pasted picture's file: `[Image: source: <path>…]`.
pub(super) const PASTED_IMAGE: &str = "[Image: source: ";

/// A prompt, marked `auto` when Harness wrote it; None for system reminders, slash-command records, other text in
/// angle brackets, and the size note Claude Code adds after the agent reads an image.
pub(super) fn message(text: &str) -> Option<Kind> {
    if text.starts_with("[Request interrupted") {
        return Some(Kind::Interrupted);
    }
    if text.starts_with('<') || is_image_size_note(text) {
        return None;
    }
    let text = unwrap_pastes(text);
    let text = text.trim();
    let (auto, text) = text.strip_prefix(crate::tmux::HORSE).map_or((false, text), |rest| (true, rest));
    Some(Kind::Message { text: text.trim().to_string(), auto })
}

/// Whether `text` is only Claude Code's note on an image's size, such as `[Image: original 2880x1800, displayed at
/// 2420x1512. Multiply coordinates by 1.19 to map to original image.]`, which names no file to show.
fn is_image_size_note(text: &str) -> bool {
    let text = text.trim();
    text.starts_with("[Image: original ") && text.ends_with(']') && !text.contains('\n')
}

/// `text` without the `<pasted_content id="X">` … `</pasted_content id="X">` wrapper Claude Code puts
/// around pasted input, which is how Harness sends messages. Other angle-bracket text is kept.
/// shortcut: an empty paste (`>\n</…`) is left wrapped; Harness never sends an empty message.
pub(super) fn unwrap_pastes(text: &str) -> String {
    const OPEN: &str = "<pasted_content id=\"";
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(OPEN) {
        let block = rest[i + OPEN.len()..].split_once("\">").and_then(|(id, body)| {
            if id.is_empty() || id.contains(['"', '<', '>', '\n']) {
                return None;
            }
            // Claude Code puts the pasted text on lines of its own; tags quoted inline in a message are text.
            let body = body.strip_prefix('\n')?;
            let close = format!("\n</pasted_content id=\"{id}\">");
            let end = body.find(&close)?;
            Some((&body[..end], &body[end + close.len()..]))
        });
        match block {
            Some((inner, after)) => {
                out.push_str(&rest[..i]);
                out.push_str(inner);
                rest = after;
            }
            // Not a whole block: keep the `<` and look on from after it.
            None => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Model of the last assistant turn, whether the session is mid-task or waiting on a background task it started, whether it is asking, the question's text
/// (see `Session::question`), its unanswered AskUserQuestion (`Asked`), whether it is `Cold`, the tokens its context holds and the addresses of the
/// previews it left running (see `BackgroundTasks`), from the transcript. The session record's own `status` goes stale, so it is not used.
#[allow(clippy::type_complexity)]
pub(super) fn read_transcript(
    dir: &Path,
    id: &str,
) -> Option<(Option<String>, bool, bool, Option<String>, Option<Asked>, Option<Cold>, Option<u64>, Vec<String>)> {
    let path = dir.join(format!("{id}.jsonl"));
    let recent = is_recent(&path, STALE);
    let idle = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let mut lines = read_tail(&path)?;
    lines.reverse();
    let model = find_newest_model(&lines);
    let last_turn = lines.iter().find(|v| is_turn(v));
    // A session waiting on its own background task is at work however long the task stays quiet; a preview it left
    // running for the user is not work.
    let (waiting_on_task, previews) = read_background_tasks(&path);
    let working = (recent && last_turn.is_some_and(is_mid_turn)) || waiting_on_task;
    let asking = last_turn.is_some_and(|v| is_asking(v, working));
    let question = last_turn.filter(|_| asking).and_then(find_question);
    let asked = last_turn.filter(|_| asking).and_then(asked_in);
    let context = count_context_tokens(&lines);
    let cold = find_cold_cache(idle, context);
    Some((model, working, asking, question, asked, cold, context, previews))
}
