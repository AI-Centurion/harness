//! Keeping the messages an agent had not read when a switch stopped it.

use super::*;
use crate::agent::SentMessage;

/// What Harness tells an agent it starts again. One the agent never read is not sent on: the next start says its own.
const RESTART_NOTES: [&str; 6] = [
    CUT_OFF,
    CONTINUE,
    LOGIN_ENDED,
    DISK_FREED,
    MOVED_TO_TERMINAL,
    MOVED_FROM_TERMINAL,
];

/// Leaves each message that `item`'s stopped agent in `pane` was sent and that its session's transcript never took in,
/// in order, for `deliver_messages` to post once the agent runs again. Called before the agent's inbox and its saved
/// launch command are written again: the first holds the messages, the second dates the agent's start.
pub(super) fn keep_unread_messages(
    app: &AppHandle,
    item: &QueueItem,
    pane: &str,
    transcript: &Path,
) -> Result<(), String> {
    let launch = std::fs::metadata(data_dir(app)?.join(format!("launch-{}.sh", item.id)))
        .and_then(|m| m.modified())
        .ok();
    let since = launch
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs_f64());
    let texts: Vec<String> = find_unread(pane, transcript, since)?
        .iter()
        .map(|m| with_saved_images(app, m))
        .collect();
    with_db(&app.state::<Db>(), |c| leave_messages(c, item.id, &texts))?;
    // They wait in the database now, so a second try after a failed switch must not find them again.
    if crate::agent::is_json(pane) {
        crate::agent::remove_inbox(pane)
    } else {
        Ok(())
    }
}

/// The messages the agent in `pane` was sent since `since` (Unix seconds) that `transcript` never took in, in order:
/// from its inbox, or, for one in a terminal, from the transcript's record of what waited behind its turn.
pub(super) fn find_unread(
    pane: &str,
    transcript: &Path,
    since: f64,
) -> Result<Vec<SentMessage>, String> {
    if !crate::agent::is_json(pane) {
        let typed = sessions::unread_typed_messages(transcript, since);
        return Ok(typed
            .into_iter()
            .map(|text| SentMessage {
                text,
                images: vec![],
            })
            .collect());
    }
    let mut sent = crate::agent::sent_messages(pane)?;
    let texts: Vec<&str> = sent.iter().map(|m| m.text.as_str()).collect();
    let unread = sessions::unread_messages(transcript, since, &texts);
    let mut index = 0..;
    sent.retain(|_| index.next().is_some_and(|i| unread.contains(&i)));
    Ok(sent)
}

/// `message`'s text with each of its images saved as a file and named on a line of its own, as the app sends a message
/// with images (`attachments::split`).
fn with_saved_images(app: &AppHandle, message: &SentMessage) -> String {
    let mut lines: Vec<String> = Some(message.text.clone())
        .filter(|t| !t.is_empty())
        .into_iter()
        .collect();
    for image in &message.images {
        match crate::attachments::save(app, image) {
            Ok(path) => lines.push(path),
            Err(e) => eprintln!("queue: could not keep an image of an unread message: {e}"),
        }
    }
    lines.join("\n")
}

/// Leaves the unread messages `texts` for item `id`'s agent, all or none: one that starts with Harness's horse as
/// Harness's, any other as the user's. Restart notes and slash commands, which no transcript records as a prompt, are
/// left out.
pub(super) fn leave_messages(
    c: &rusqlite::Connection,
    id: i64,
    texts: &[String],
) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    for text in texts {
        let from_harness = text.strip_prefix(tmux::HORSE);
        let message = from_harness.unwrap_or(text);
        if !message.is_empty() && !is_slash_command(message) && !RESTART_NOTES.contains(&message) {
            db::add_pending_message(&tx, id, message, from_harness.is_some())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Whether `text` is a slash command such as `/model opus`, not a message that starts with a file's path.
fn is_slash_command(text: &str) -> bool {
    let command = text
        .split_whitespace()
        .next()
        .and_then(|word| word.strip_prefix('/'));
    command.is_some_and(|name| !name.is_empty() && !name.contains(['/', '.']))
}
