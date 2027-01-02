//! Who may do what from a phone or an invited person's browser (remote.rs): the access each tunnel gets, from the
//! public key the browser proved it holds in the Noise handshake and what it brought with it (a pairing code from the
//! Pair phone dialog, or an invite link), and the label that says which commands each access may run.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db::shared;

/// What a tunnel may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    None,
    /// One of the owner's own devices allowed to read: sees everything, changes nothing but the chats.
    Read,
    /// A person invited to a chat: sees only their chats and the projects in them (guest.rs), and posts to their chats.
    Guest,
    /// The owner, from a device paired with Full access.
    Full,
}

/// Who is on the other end of a tunnel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Peer {
    /// The browser's public key, base64url.
    pub key: String,
    /// The device's name, or the name a guest typed.
    pub name: String,
}

/// Who runs a command with Read or Guest access: remote.rs `call` sets it in the command's arguments as `caller`. A
/// command that takes `caller: Option<Caller>` gets None from the owner (the Mac's window, a paired phone, a
/// conversation's Harness tools).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caller {
    /// The caller's public key.
    pub login: String,
    pub name: String,
}

/// The access decision for one tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Grant(Access),
    /// One of the owner's devices with a pairing code that was used or too old, until the owner answers on the Mac.
    Ask,
    Refuse,
}

/// What a browser sends in the first handshake message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Hello {
    /// The pairing code from the Pair phone dialog's QR code, on the first connection.
    pub pair: Option<String>,
    /// The code from an invite link, on the guest's first connection.
    pub invite: Option<String>,
    /// From the page a phone opened a server at, instead of the phone page: the ticket from its address, or nothing when
    /// it comes back (remote/phone_servers.rs).
    pub server: Option<String>,
    /// The device's name, or the guest's.
    #[serde(default)]
    pub name: String,
}

/// The decision for a key the database knows: `device`, the access given to one of the owner's devices (`full`,
/// `read`, `asking` or `refused`); `invited`, whether it is a guest in a chat that has not ended.
pub fn decide(device: Option<&str>, invited: bool) -> Decision {
    match device {
        Some("full") => Decision::Grant(Access::Full),
        Some("read") => Decision::Grant(Access::Read),
        Some("asking") => Decision::Ask,
        Some(_) => Decision::Refuse,
        None if invited => Decision::Grant(Access::Guest),
        None => Decision::Refuse,
    }
}

/// What came of a browser's first message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    pub decision: Decision,
    pub peer: Peer,
    /// The device asked for the first time, so the Mac tells the owner.
    pub asked: bool,
}

/// Uses up the pairing code or invite link `hello` brings, recording the device or the guest under `key`, then
/// decides from what the database knows. `hash` turns a code into what the database keeps.
pub fn admit(c: &Connection, key: &str, hello: &Hello, hash: impl Fn(&str) -> String) -> Result<Admitted, String> {
    let name: String = hello.name.trim().chars().take(60).collect();
    let mut asked = false;
    if let Some(code) = &hello.pair {
        match shared::take_pairing_code(c, &hash(code))? {
            Some(access) => shared::add_device(c, key, or(&name, "Phone"), &access)?,
            None if shared::device(c, key)?.is_none() => asked = shared::ask_access(c, key, or(&name, "Phone"))?,
            None => {}
        }
    }
    if let Some(code) = &hello.invite {
        if let Some(chat) = shared::take_invite_link(c, &hash(code))? {
            shared::invite(c, chat, key, or(&name, "Guest"))?;
        }
    }
    let device = shared::device(c, key)?;
    let decision = decide(device.as_ref().map(|d| d.access.as_str()), shared::is_invited(c, key)?);
    let name = match (&device, &decision) {
        (Some(d), _) => d.name.clone(),
        (None, Decision::Grant(Access::Guest)) => shared::guest_name(c, key)?.unwrap_or_default(),
        _ => name,
    };
    Ok(Admitted { decision, peer: Peer { key: key.into(), name }, asked })
}

fn or<'a>(name: &'a str, fallback: &'a str) -> &'a str {
    if name.is_empty() { fallback } else { name }
}

/// What a command does, for deciding who may run it from a phone or a guest's browser. Every command has one (see `LABELS`);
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
    /// Never from a phone or a guest's browser: it acts on the Mac's screen, changes phone access, or has its own route.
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
    ("branch_changes", Read),
    ("branch_file_diff", Read),
    ("browse_files", Read),
    ("checkout_folder", Read),
    ("commented_pull_requests", Read),
    ("folder_repos", Read),
    ("get_collapsed_groups", Read),
    ("get_expanded_work_rows", Read),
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
    ("pull_request_status", Read),
    ("pull_request_file_diff", Read),
    ("pull_request_file_image", Read),
    ("pull_request_image", Read),
    ("pull_request_text", Read),
    ("pull_request_tokens", Read),
    ("pull_request_url", Read),
    ("pull_requests", Read),
    ("list_issues", Read),
    ("issue_detail", Read),
    ("saved_issue", Read),
    ("ticket_issue", Read),
    ("saved_ticket_issue", Read),
    ("issue_errors", Read),
    ("queue_ahead", Read),
    ("queue_brief", Read),
    ("queue_history", Read),
    ("queue_image", Read),
    ("queue_paused", Read),
    ("queue_tool_counts", Read),
    ("queue_working_limit", Read),
    ("queue_full_limits", Read),
    ("raw_prompt", Read),
    ("prompt_size", Read),
    ("item_github_runs", Read),
    ("github_run_jobs", Read),
    ("github_step_log", Read),
    ("background_commands", Read),
    ("background_command_output", Read),
    ("read_attachment", Read),
    // Saves an image someone adds to a message, chat messages included, so guests may too; remote.rs `attach` runs it
    // for the raw body and keeps it under attachments::MAX.
    ("save_attachment", Read),
    ("read_claude_image", Read),
    ("read_file", Read),
    ("read_file_image", Read),
    ("file_github_url", Read),
    ("read_markdown", Read),
    ("release_history", Read),
    ("saved_pull_request_diff", Read),
    ("session_artifacts", Read),
    ("slack_custom_emoji", Read),
    ("stop_server", Write),
    ("server_page_link", Write),
    ("swept_pull_requests", Read),
    ("tmux_sessions", Read),
    ("transcript_log", Read),
    ("update_status", Read),
    ("whoami", Read),
    // Reads for the owner only.
    ("account_usage", Private),
    ("tickets_closed_today", Private),
    ("global_metrics", Private),
    ("list_devices", Private),
    ("phone_usage", Private),
    ("folder_options", Private),
    ("github_owners", Private),
    ("owner_repos", Private),
    ("folder_places", Private),
    ("get_plugins", Private),
    ("get_settings", Private),
    ("list_claude_accounts", Private),
    ("slack_status", Private),
    // Jira is the owner's alone: what it holds is not on GitHub, where a reader could see it anyway.
    ("jira_account", Private),
    ("search_jira_projects", Private),
    ("jira_projects", Private),
    ("jira_epics", Private),
    ("jira_issues", Private),
    ("saved_jira_issue", Private),
    ("jira_issue", Private),
    ("slack_voice", Private),
    ("slack_reaction_uses", Private),
    ("slack_threads", Private),
    ("messaging_enabled", Private),
    ("whatsapp_status", Private),
    ("google_messages_status", Private),
    ("instagram_status", Private),
    ("messenger_status", Private),
    ("telegram_status", Private),
    ("discord_status", Private),
    ("linkedin_status", Private),
    ("gmail_status", Private),
    ("gmail_tab_emails", Private),
    ("set_gmail_tab_emails", Write),
    ("teams_status", Private),
    ("google_status", Private),
    ("recent_drive_items", Private),
    ("find_drive_items", Private),
    ("add_drive_context", Write),
    ("name_inbox_contact", Write),
    ("inbox_conversations", Private),
    ("inbox_messages", Private),
    ("inbox_attachment", Private),
    ("read_inbox_conversation", Write),
    ("open_inbox_conversation", Write),
    ("end_inbox_conversation", Write),
    ("mute_inbox_conversation", Write),
    ("send_inbox_message", Write),
    ("largest_outgoing_file", Private),
    ("new_outgoing_file", Write),
    ("add_outgoing_file_part", Write),
    ("remove_outgoing_file", Write),
    ("send_inbox_file", Write),
    ("send_email_reply", Write),
    ("bring_claude_into_inbox_conversation", Write),
    ("update_inbox_claude", Write),
    ("set_inbox_projects", Write),
    ("comment_threads", Private),
    ("comment_thread_comments", Private),
    ("list_system_runs", Private),
    ("start_issue_report", Write),
    ("list_timers", Private),
    ("timer_runs", Private),
    ("ticket_timer_finding", Write),
    ("see_timer_run", Write),
    ("add_timer", Write),
    ("update_timer", Write),
    ("pause_timer", Write),
    ("delete_timer", Write),
    ("github_timer_options", Private),
    ("timer_secret_names", Private),
    ("github_timer_results", Private),
    ("slack_thread_messages", Private),
    ("slack_image", Private),
    ("read_slack_thread", Write),
    ("end_slack_thread", Write),
    ("mute_slack_sender", Write),
    ("unmute_slack_sender", Write),
    ("bring_claude_into_slack_thread", Write),
    ("update_slack_claude", Write),
    ("send_to_slack", Write),
    ("set_slack_projects", Write),
    ("slack_post_reply", Write),
    ("refresh_slack_thread", Write),
    ("read_comment_thread", Write),
    ("end_comment_thread", Write),
    ("reply_to_comment_thread", Write),
    ("list_paused_claude_accounts", Private),
    ("list_claude_account_thresholds", Private),
    ("pending_plugins", Private),
    ("push_status", Private),
    ("rank_repos", Private),
    ("rules_last_update", Private),
    ("repo_suggestions", Private),
    ("secret_requests", Private),
    ("invites", Private),
    // The owner's own view.
    ("save_collapsed_groups", Own),
    ("save_expanded_work_row", Own),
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
    ("create_github_repo", Write),
    ("add_folder_place", Write),
    ("create_folder", Write),
    ("create_project", Write),
    ("decide_device", Write),
    ("restore_rules_before_update", Write),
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
    ("hold_queue_item", Write),
    ("interrupt_pane", Write),
    ("set_agent_model", Write),
    ("create_invite_link", Write),
    ("leave_checks", Write),
    ("merge_pull_request", Write),
    ("triage_issue", Write),
    ("wont_fix_issue", Write),
    ("dismiss_issue_error", Write),
    ("add_jira_project", Write),
    ("set_jira_project_filters", Write),
    ("remove_jira_project", Write),
    ("comment_on_jira_issue", Write),
    ("triage_jira_issue", Write),
    ("move_queue_item", Write),
    ("nest_item", Write),
    ("unnest_item", Write),
    ("move_queue_item_to_project", Write),
    ("open_clarify", Write),
    ("open_in_terminal", Write),
    ("mark_rules_update_seen", Write),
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
    ("set_project_github_runner_account", Write),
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
    ("set_worker_location", Write),
    // Brings a pane to the front of its tmux window: it changes what the owner's terminal shows.
    ("show_pane", Write),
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
    ("pairing_link", Mac),
    ("push_phones", Mac),
    ("remote_access", Mac),
    ("remove_push_phone", Mac),
    ("set_remote_access", Mac),
    // Setting up the relay signs in to the owner's Cloudflare account in the Mac's browser.
    ("set_up_own_relay", Mac),
    ("cancel_own_relay_sign_in", Mac),
    // Claude accounts are managed at the Mac only.
    ("add_claude_account", Mac),
    ("main_claude_token_saved", Mac),
    ("create_main_claude_token", Mac),
    ("send_main_claude_token_code", Mac),
    ("cancel_main_claude_token", Mac),
    ("save_main_claude_token", Mac),
    ("remove_claude_account", Mac),
    ("set_claude_account_paused", Mac),
    ("select_claude_account", Mac),
    ("set_claude_account_threshold", Mac),
    // Slack sign-in opens the Mac's browser and its token is the owner's; both are managed at the Mac only.
    ("link_whatsapp", Mac),
    ("unlink_whatsapp", Mac),
    ("link_google_messages", Mac),
    ("unlink_google_messages", Mac),
    ("link_instagram", Mac),
    ("unlink_instagram", Mac),
    ("link_messenger", Mac),
    ("unlink_messenger", Mac),
    ("link_telegram", Mac),
    ("unlink_telegram", Mac),
    // The Telegram password and API credentials are typed at the Mac, like the rest of linking.
    ("submit_telegram_password", Mac),
    ("telegram_api_credentials", Mac),
    ("save_telegram_api_credentials", Mac),
    ("link_discord", Mac),
    ("unlink_discord", Mac),
    ("link_linkedin", Mac),
    ("unlink_linkedin", Mac),
    ("link_gmail", Mac),
    ("unlink_gmail", Mac),
    ("link_teams", Mac),
    ("unlink_teams", Mac),
    ("save_email_attachment", Mac),
    ("google_sign_in", Mac),
    ("google_cancel_sign_in", Mac),
    ("google_sign_out", Mac),
    ("slack_sign_in", Mac),
    ("slack_cancel_sign_in", Mac),
    ("slack_sign_out", Mac),
    ("connect_jira", Mac),
    ("disconnect_jira", Mac),
    // The GitHub App's private key is read from a file on the Mac, or comes from GitHub through the Mac's browser.
    ("github_app_id", Mac),
    ("save_github_app", Mac),
    ("remove_github_app", Mac),
    ("project_repositories", Mac),
    ("create_github_app", Mac),
    ("cancel_github_app_creation", Mac),
    // Which Claude token the runs on GitHub use; a project's own choice is open to the phone, as its account is.
    ("repositories_with_own_claude_token", Mac),
    ("replace_repository_claude_token", Mac),
    ("github_runner_account", Mac),
    ("set_github_runner_account", Mac),
    ("set_slack_mentions", Mac),
    ("set_slack_reaction", Mac),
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
    // The phone and guests do these another way: a stream of the tunnel (remote/follow.rs).
    ("join_follow_session", Mac),
    ("send_to_follow_session", Mac),
    ("leave_follow_session", Mac),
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
