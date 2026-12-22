//! Delivering queued messages to agents, and announcing new Harness commands.

use super::*;

/// What `deliver_messages` does with a message left for an item's agent.
#[derive(Debug, PartialEq)]
pub(super) enum Delivery<'a> {
    /// Types it into the agent's pane (a tmux pane or a `json:` agent).
    Post(&'a str),
    /// Keeps it for a later step: the agent is starting, switching, or not running yet.
    Wait,
    /// Deletes it: there is no such item, or its agent has ended.
    Drop,
}

/// Whether item `item` runs an agent that may be sent a message: a conversation, or a queue worker that has not ended.
pub(super) fn runs_agent(item: &QueueItem) -> bool {
    item.archived_at.is_none() && matches!(item.state.as_str(), "talking" | "working" | "checks")
}

/// What to do with a message for item `item` (None when the item is gone), given the panes and agents that run
/// (`live`), whether the queue leaves the item alone for now (`settling`: `left_alone`), and whether Harness wrote the
/// message (`harness`): only those go to a queue worker; any other goes to a conversation alone. A `harness message` is
/// flagged as Harness's, but main.rs `message_cli` leaves it only for a conversation. An
/// agent that died is not live until `restart_agents`, which runs first in every `step`, has resumed it; the message
/// waits until then. A worker with no pane has ended; a conversation with none is starting.
pub(super) fn delivery<'a>(
    item: Option<&'a QueueItem>,
    live: &HashSet<String>,
    settling: bool,
    harness: bool,
) -> Delivery<'a> {
    let Some(item) = item.filter(|i| runs_agent(i) && (harness || i.state == "talking")) else {
        return Delivery::Drop;
    };
    match item.worker_pane.as_deref() {
        Some(pane) if live.contains(pane) && !settling => Delivery::Post(pane),
        None if item.state != "talking" => Delivery::Drop,
        _ => Delivery::Wait,
    }
}

/// Posts each message left for an item's agent into it: one Harness wrote (`announce_commands`, or a `harness message`
/// left for a conversation by main.rs) after Harness's horse, so the log shows it as Harness's; any other as the user's
/// own message, the way the app sends one typed in it. A message that cannot be posted yet, or whose posting failed, stays for the
/// next step; one for an agent that has ended is dropped.
pub(super) fn deliver_messages(app: &AppHandle, live: &HashSet<String>) -> Result<(), String> {
    let db = app.state::<Db>();
    for message in with_db(&db, db::pending_messages)? {
        // A message for a nested ticket goes to its bundle's worker while that runs.
        let item = with_db(&db, |c| {
            db::queue_item(c, message.item_id).map(|i| agent_of(c, i))
        })
        .ok();
        let settling = item.as_ref().is_some_and(|i| left_alone(app, i));
        match delivery(item.as_ref(), live, settling, message.harness) {
            Delivery::Wait => continue,
            Delivery::Post(pane) => {
                let send = if message.harness {
                    tmux::send_auto
                } else {
                    tmux::send
                };
                if let Err(e) = send(pane, &[], &message.text) {
                    eprintln!(
                        "queue: item {}: could not post the message left for it: {e}",
                        message.item_id
                    );
                    continue;
                }
            }
            Delivery::Drop => eprintln!(
                "queue: item {} has no running agent; dropped the message left for it.",
                message.item_id
            ),
        }
        with_db(&db, |c| db::remove_pending_message(c, message.id))?;
    }
    Ok(())
}

pub(super) const NEW_COMMANDS: &str =
    prompts::text(include_str!("../../../prompts/messages/new-commands.md"));

/// At start-up: tells every agent still running from before the app started (`runs_agent`, with a pane) about the
/// `harness` commands in `commands` that agents have not been told about (update.rs `announced_commands`), with a
/// message `deliver_messages` posts once the agent is live. Agents started from now on have them in their rules. On a
/// first run it only records `commands` as told.
pub fn announce_commands(
    conn: &rusqlite::Connection,
    commands: &[crate::HarnessCommand],
) -> Result<(), String> {
    let names: Vec<&str> = commands.iter().map(|c| c.name).collect();
    let Some(told) = crate::update::announced_commands(conn)? else {
        crate::update::set_announced_commands(conn, &names)?;
        return Ok(());
    };
    let new: Vec<&crate::HarnessCommand> = commands
        .iter()
        .filter(|c| !told.iter().any(|t| t == c.name))
        .collect();
    if !new.is_empty() {
        let text = new_commands_message(&new);
        for item in db::all_queue_items(conn)?
            .iter()
            .filter(|i| runs_agent(i) && i.worker_pane.is_some())
        {
            db::add_pending_message(conn, item.id, &text, true)?;
        }
    }
    // Only the current names: a command a downgrade took away is told about again when an upgrade brings it back.
    if told != names {
        crate::update::set_announced_commands(conn, &names)?;
    }
    Ok(())
}

/// The message telling an agent about commands `new`: each one's usage, after `harness-command`, and what it does.
pub(super) fn new_commands_message(new: &[&crate::HarnessCommand]) -> String {
    let lines: Vec<String> = new
        .iter()
        .map(|c| format!("- `{} {}`: {}", prompts::COMMAND, c.usage, c.about))
        .collect();
    prompts::fill(NEW_COMMANDS, &[("commands", &lines.join("\n"))])
}
