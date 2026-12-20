//! Who may do what over the phone server (remote.rs): the access each request gets, worked out from the listener it
//! came in on, the pairing token and the caller's Tailscale identity, and the label that says which commands each
//! access may run.
//!
//! On loopback (behind `tailscale serve`) any process on the Mac can connect and claim any identity, so only the token
//! counts there and the `Tailscale-User-Login` header is never read. On the Tailscale address Tailscale itself vouches
//! for the peer: `tailscale whois` names the person and device behind its address.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db::shared::{self, Device};

/// What a request may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    None,
    /// One of the owner's own devices allowed to read: sees everything, changes nothing but the chats.
    Read,
    /// A person invited to a chat: sees only their chats and the projects in them (guest.rs), and posts to their chats.
    Guest,
    /// The owner, from a device holding the token.
    Full,
}

/// Which listener a request came in on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listener {
    /// 127.0.0.1, behind `tailscale serve`'s HTTPS address.
    Loopback,
    /// The Mac's Tailscale address.
    Tailnet,
}

/// Who is on the other end of a request on the Tailscale address, from `tailscale whois`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peer {
    pub device: Device,
    /// The person's display name.
    pub name: String,
}

/// Who runs a command with Read or Guest access: remote.rs `call` sets it in the command's arguments as `caller`. A command
/// that takes `caller: Option<Caller>` gets None from the owner (the Mac's window, a paired phone, the assistant).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caller {
    pub login: String,
    pub name: String,
}

/// The access decision for one request, before the route is looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Grant(Access),
    /// The owner's device holds the token but was never paired on the Tailscale address: the pairing page pairs it.
    Pair,
    /// The owner's login on a device that is neither paired nor answered: the Mac is asked.
    Ask,
    /// Nothing: the pairing page, or a refusal.
    Refuse,
}

/// What the database says about a peer's device and login.
#[derive(Debug, Clone, Copy, Default)]
pub struct Known<'a> {
    pub pinned: bool,
    pub invited: bool,
    /// `asking`, `read` or `refused`, for one of the owner's devices that asked.
    pub answer: Option<&'a str>,
}

/// The decision for a request. `token`: it carries the pairing token. `peer`: who `tailscale whois` says it is, on the
/// Tailscale address only (None when whois failed). `owner`: the login signed in to Tailscale on this Mac.
pub fn decide(listener: Listener, token: bool, peer: Option<&Peer>, owner: Option<&str>, known: Known) -> Decision {
    let Listener::Tailnet = listener else {
        return if token { Decision::Grant(Access::Full) } else { Decision::Refuse };
    };
    let Some(peer) = peer.filter(|p| !p.device.id.is_empty()) else { return Decision::Refuse };
    let is_owner = owner.is_some_and(|o| !o.is_empty() && o == peer.device.login);
    if token && known.pinned {
        return Decision::Grant(Access::Full);
    }
    if token && is_owner {
        return Decision::Pair;
    }
    if known.invited {
        return Decision::Grant(Access::Guest);
    }
    if !is_owner {
        return Decision::Refuse;
    }
    match known.answer {
        Some("read") => Decision::Grant(Access::Read),
        Some("refused") => Decision::Refuse,
        _ => Decision::Ask,
    }
}

/// `decide` with what the database knows about `peer`.
pub fn decide_with(c: &Connection, listener: Listener, token: bool, peer: Option<&Peer>, owner: Option<&str>) -> Result<Decision, String> {
    let answer;
    let known = match peer.filter(|_| listener == Listener::Tailnet) {
        Some(p) => {
            answer = shared::device_access(c, &p.device.id)?;
            Known { pinned: shared::is_pinned(c, &p.device.id)?, invited: shared::is_invited(c, &p.device.login)?, answer: answer.as_deref() }
        }
        None => Known::default(),
    };
    Ok(decide(listener, token, peer, owner, known))
}

/// Reads `tailscale whois --json <ip>`. None when nobody is signed in on the device (a tagged device) or it is not
/// in the tailnet.
pub fn parse_whois(json: &str) -> Option<Peer> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let login = v["UserProfile"]["LoginName"].as_str().filter(|l| !l.is_empty() && *l != "tagged-devices")?;
    let id = v["Node"]["StableID"].as_str().filter(|i| !i.is_empty())?;
    let node = &v["Node"];
    let name = node["ComputedName"].as_str().or(node["Hostinfo"]["Hostname"].as_str()).unwrap_or_else(|| node["Name"].as_str().unwrap_or_default().split('.').next().unwrap_or_default());
    Some(Peer {
        device: Device { id: id.into(), login: login.into(), name: name.into(), os: node["Hostinfo"]["OS"].as_str().unwrap_or_default().into() },
        name: v["UserProfile"]["DisplayName"].as_str().filter(|n| !n.is_empty()).unwrap_or(login).into(),
    })
}

/// What a command does, for deciding who may run it over the phone server. Every command has one (see `LABELS`);
/// one without is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Reads only what Harness shows: Read access may run it.
    Read,
    /// Changes something: Full access only.
    Write,
    /// Reads something only the owner should see (accounts, secrets' names, plugins, settings): Full access only.
    Private,
    /// Saves the owner's own view (what was seen, collapsed or pinned): for Read access it does nothing and answers null.
    Own,
    /// The chat: Read access may run it, and it may change the chat.
    Chat,
    /// Never over the phone server: it acts on the Mac's screen, changes phone access, or has its own route.
    Mac,
}

/// What `call` does with a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Run,
    /// Answer null without running it.
    Skip,
    Refuse(String),
}

pub fn verdict(cmd: &str, access: Access) -> Verdict {
    let Some(label) = label(cmd) else { return Verdict::Refuse(format!("{cmd} has no access label, so it cannot be used from a phone.")) };
    match (label, access) {
        (Label::Mac, _) => Verdict::Refuse(format!("{cmd} cannot be used from a phone.")),
        (_, Access::None) => Verdict::Refuse("This device has no access.".into()),
        (_, Access::Guest) if crate::guest::scope(cmd) == crate::guest::Scope::Refuse => {
            Verdict::Refuse(format!("{cmd} is not open to people invited to a chat."))
        }
        (_, Access::Guest) => Verdict::Run,
        (Label::Read | Label::Chat, _) | (_, Access::Full) => Verdict::Run,
        (Label::Own, Access::Read) => Verdict::Skip,
        (Label::Write | Label::Private, Access::Read) => Verdict::Refuse(format!("Read only: {cmd} needs the owner's own device.")),
    }
}

pub fn label(cmd: &str) -> Option<Label> {
    LABELS.iter().find(|(name, _)| *name == cmd).map(|(_, l)| *l)
}

use Label::*;

/// Every command the window can run, and its label. commands/mod.rs's tests fail when a `#[tauri::command]` is
/// missing here or a name here is no command.
pub const LABELS: &[(&str, Label)] = &[
    // Reads.
    ("agent_account_kind", Read),
    ("app_version", Read),
    ("assistant_state", Read),
    ("branch_changes", Read),
    ("branch_file_diff", Read),
    ("browse_files", Read),
    ("checkout_folder", Read),
    ("commented_pull_requests", Read),
    ("folder_repos", Read),
    ("get_collapsed_groups", Read),
    ("get_pr_pins", Read),
    ("get_project_settings", Read),
    ("get_project_state", Read),
    ("get_seen", Read),
    ("git_repo", Read),
    ("health", Read),
    ("list_all_queue", Read),
    ("list_archived_queue", Read),
    ("list_projects", Read),
    ("list_queue", Read),
    ("list_remote_sessions", Read),
    ("markdown_files", Read),
    ("metric_items", Read),
    ("origin_url", Read),
    ("pane_dialog", Read),
    ("pane_prompting", Read),
    ("pending_merge", Read),
    ("pr_verdicts", Read),
    ("project_metrics", Read),
    ("code_quality_status", Read),
    ("pull_request_diff", Read),
    ("pull_request_file_diff", Read),
    ("pull_request_file_image", Read),
    ("pull_request_image", Read),
    ("pull_request_text", Read),
    ("pull_request_tokens", Read),
    ("pull_request_url", Read),
    ("pull_requests", Read),
    ("list_issues", Read),
    ("issue_detail", Read),
    ("queue_ahead", Read),
    ("queue_brief", Read),
    ("queue_history", Read),
    ("queue_image", Read),
    ("queue_paused", Read),
    ("queue_tool_counts", Read),
    ("queue_working_limit", Read),
    ("queue_full_limits", Read),
    ("raw_prompt", Read),
    ("read_attachment", Read),
    // Saves an image someone adds to a message, chat messages included, so guests may too; remote.rs `attach` runs it
    // for the raw body and keeps it under attachments::MAX.
    ("save_attachment", Read),
    ("read_claude_image", Read),
    ("read_file", Read),
    ("file_github_url", Read),
    ("read_markdown", Read),
    ("release_history", Read),
    ("repo_folder", Read),
    ("saved_pull_request_diff", Read),
    ("session_artifacts", Read),
    ("stop_server", Write),
    ("swept_pull_requests", Read),
    ("teleport_repo", Read),
    ("tmux_sessions", Read),
    ("transcript_log", Read),
    ("update_status", Read),
    ("whoami", Read),
    // Reads for the owner only.
    ("account_usage", Private),
    ("tickets_closed_today", Private),
    ("global_metrics", Private),
    ("device_requests", Private),
    ("folder_options", Private),
    ("get_plugins", Private),
    ("get_settings", Private),
    ("list_claude_accounts", Private),
    ("slack_status", Private),
    ("slack_voice", Private),
    ("slack_threads", Private),
    ("list_system_runs", Private),
    ("start_feature_request", Write),
    ("list_timers", Private),
    ("timer_findings", Private),
    ("add_timer", Write),
    ("update_timer", Write),
    ("pause_timer", Write),
    ("delete_timer", Write),
    ("slack_thread_messages", Private),
    ("slack_image", Private),
    ("read_slack_thread", Write),
    ("end_slack_thread", Write),
    ("bring_claude_into_slack_thread", Write),
    ("update_slack_claude", Write),
    ("send_to_slack", Write),
    ("set_slack_projects", Write),
    ("slack_post_reply", Write),
    ("list_paused_claude_accounts", Private),
    ("list_claude_account_thresholds", Private),
    ("pending_plugins", Private),
    ("push_status", Private),
    ("rank_repos", Private),
    ("repo_suggestions", Private),
    ("secret_requests", Private),
    ("tailnet_people", Private),
    // The owner's own view.
    ("save_collapsed_groups", Own),
    ("save_project_state", Own),
    ("save_seen", Own),
    ("set_pr_pins", Own),
    // The chats: everyone in one may read it, post to it, and start and cast votes in it, and list the chats they are in.
    ("cast_vote", Chat),
    ("chat_messages", Chat),
    ("list_chats", Chat),
    ("post_chat", Chat),
    ("start_vote", Chat),
    // Changes.
    ("add_finishing_item", Write),
    ("add_important_file", Write),
    ("add_project_context", Write),
    ("add_queue_item", Write),
    ("add_queue_note", Write),
    ("add_reviewer_and_approve", Write),
    ("answer_clarify", Write),
    ("answer_question", Write),
    ("approve_pull_request", Write),
    ("archive_item", Write),
    ("archive_project", Write),
    ("back_to_json", Write),
    ("cancel_secret", Write),
    ("cancel_wait_to_merge", Write),
    ("clean_up_merged", Write),
    ("clone_repo", Write),
    ("confirm_queue_item", Write),
    ("create_project", Write),
    ("decide_device", Write),
    ("decide_plugin", Write),
    ("delete_project", Write),
    ("delete_queue_item", Write),
    ("disable_auto_merge", Write),
    ("edit_queue_brief", Write),
    ("edit_queue_text", Write),
    ("enable_auto_merge", Write),
    ("end_agent", Write),
    ("end_chat", Write),
    ("new_chat", Write),
    ("end_cloud", Write),
    ("hold_queue_item", Write),
    ("interrupt_pane", Write),
    ("invite_people", Write),
    ("leave_checks", Write),
    ("merge_pull_request", Write),
    ("triage_issue", Write),
    ("wont_fix_issue", Write),
    ("move_queue_item", Write),
    ("nest_item", Write),
    ("unnest_item", Write),
    ("move_queue_item_to_project", Write),
    ("open_clarify", Write),
    ("open_in_terminal", Write),
    ("push_subscribe", Write),
    ("push_unsubscribe", Write),
    ("ready_pull_request", Write),
    ("remove_device", Write),
    ("remove_important_file", Write),
    ("remove_invite", Write),
    ("remove_project_context", Write),
    ("rename_chat", Write),
    ("rename_project", Write),
    ("rename_queue_item", Write),
    ("reorder_projects", Write),
    ("restart_app", Write),
    ("restart_to_update", Write),
    ("retry_queue_item", Write),
    ("retry_work", Write),
    ("revise_queue_item", Write),
    ("save_project_settings", Write),
    ("save_secret", Write),
    ("save_settings", Write),
    ("send_chat_to_claude", Write),
    ("send_to_pane", Write),
    ("set_automatic", Write),
    ("set_chat_context", Write),
    ("set_project_account", Write),
    ("set_project_automatic", Write),
    ("set_project_dependabot_prs", Write),
    ("set_project_pr_visibility", Write),
    ("set_project_production", Write),
    ("set_project_session", Write),
    ("set_queue_item", Write),
    ("set_queue_item_overnight", Write),
    ("set_queue_item_paused", Write),
    ("set_automerge", Write),
    ("set_queue_paused", Write),
    ("set_queue_working_limit", Write),
    ("set_theme", Write),
    ("set_trim_prompts", Write),
    ("set_work_view", Write),
    // Brings a pane to the front of its tmux window: it changes what the owner's terminal shows.
    ("show_pane", Write),
    ("start_assistant", Write),
    ("start_cloud", Write),
    ("start_conversation", Write),
    ("start_queue_item", Write),
    ("start_queue_item_now", Write),
    ("unarchive_project", Write),
    ("unhold_queue_item", Write),
    ("update_and_merge", Write),
    ("update_pull_request_branch", Write),
    ("wait_to_merge", Write),
    // Act on the Mac's screen. The phone opens addresses itself, see src/transport.ts.
    ("open_artifact", Mac),
    ("open_gh_login", Mac),
    ("open_pull_request", Mac),
    ("open_setup_terminal", Mac),
    ("open_url", Mac),
    ("pick_folder", Mac),
    ("place_artifact", Mac),
    // Phone access settings: changing them from a phone could lock it out. The list of phones is managed at the Mac.
    ("new_remote_token", Mac),
    ("push_phones", Mac),
    ("remote_access", Mac),
    ("remove_push_phone", Mac),
    ("set_remote_access", Mac),
    // Claude accounts are managed at the Mac only.
    ("add_claude_account", Mac),
    ("remove_claude_account", Mac),
    ("set_claude_account_paused", Mac),
    ("set_claude_account_threshold", Mac),
    // Slack sign-in opens the Mac's browser and its token is the owner's; both are managed at the Mac only.
    ("slack_sign_in", Mac),
    ("slack_cancel_sign_in", Mac),
    ("slack_sign_out", Mac),
    ("set_slack_mentions", Mac),
    ("learn_slack_voice", Mac),
    ("set_slack_voice", Mac),
    // Backups push to the owner's GitHub and show the backup key: at the Mac only.
    ("backup_status", Mac),
    ("enable_backup", Mac),
    ("disable_backup", Mac),
    ("backup_key", Mac),
    // The phone does these another way: the terminal WebSocket.
    ("close_terminal", Mac),
    ("open_terminal", Mac),
    ("resize_terminal", Mac),
    ("write_terminal", Mac),
    // Dictation uses the Mac's microphone.
    ("dictation_finish", Mac),
    ("dictation_start", Mac),
    // First-start setup, at the Mac.
    ("end_setup", Mac),
    ("setup_check", Mac),
    // Records that someone is at the Mac, so phones skip notifications: from a phone it would silence that phone.
    ("mac_in_use", Mac),
];

#[cfg(test)]
mod tests;
