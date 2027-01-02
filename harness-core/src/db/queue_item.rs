//! A queue item as read from the database.

use super::*;

/// One piece of work in a project's queue: the user's text and images, and the brief the triager wrote (queue.rs).
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct QueueItem {
    pub id: i64,
    pub project_id: String,
    pub position: i64,
    /// `triaging`, `queued`, `hold` (changes being written), `failed` (the triager failed; `error` says why),
    /// `working` (a worker has it), `checks` (its pull request is open and its worker kept while the checks run),
    /// `work_failed` (its worker failed to start or died twice; `error` says why),
    /// `stopped` (the user ended its worker), or `clarify` (the triager found it unclear, and `clarify` holds its questions; or a worker reported `brief wrong`, and `worker_report` holds the report; nothing starts
    /// until a conversation with the user rewrites it and sends it back to triage).
    pub state: String,
    pub text: String,
    pub images: Vec<String>,
    pub description: Option<String>,
    /// A persona's name, or empty for none.
    pub persona: Option<String>,
    pub model: Option<String>,
    pub model_reason: Option<String>,
    /// `paper cut`, `small`, `large` or `x-large`.
    pub size: Option<String>,
    /// The running items whose briefs change the same part of a file as this queued item's, worked out when the list
    /// is read (queue.rs `fill_overlaps`); never stored. The table's `overlaps` column is no longer used.
    pub overlaps: Vec<i64>,
    /// The change the user asked for, while the triager rewrites the brief.
    pub note: Option<String>,
    pub triager_session_id: Option<String>,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// While working: the worker's tmux pane, its Claude Code session, and the branch and working tree it was given.
    pub worker_pane: Option<String>,
    pub worker_session_id: Option<String>,
    pub branch: Option<String>,
    pub worktree: Option<String>,
    pub attempts: i64,
    /// The report of a worker that stopped without finishing, while the triager rewrites the brief from it.
    pub worker_report: Option<String>,
    /// `merged`, `checks`, `conflict`, `change`, or a code-quality kind (queue.rs `CODE_QUALITY`) for an item Harness
    /// added for a pull request; None for the user's.
    pub kind: Option<String>,
    /// The item's pull request, from its worker's `done` report or the event that added it, and the folder `gh` reads
    /// it in.
    pub pr_number: Option<i64>,
    pub pr_url: Option<String>,
    pub pr_folder: Option<String>,
    /// The head commit whose failed checks were last sent to the worker, so each failure is sent once.
    pub checks_head: Option<String>,
    /// The failed checks a new worker is to fix, when the kept worker's pane had gone.
    pub pr_failure: Option<String>,
    /// `bug`, `feature` or `chore`, from the triager (always `chore` for an item a conversation added); None for items triaged before it said.
    pub category: Option<String>,
    /// The first line of the conversation that added the item without the user; None for every other item.
    pub added_by: Option<String>,
    /// Starts only in the night window and when no other item is waiting or running in any project (queue.rs `to_start`).
    pub overnight: bool,
    /// The user paused it: it does not start until resumed, and items below it start as usual (queue.rs `to_start`).
    pub paused: bool,
    /// While its worker's pane runs: the worker's number, shown on its robot; None otherwise and for conversations.
    pub agent_number: Option<i64>,
    /// The working tree Harness took from its idle worker for a waiting item; None while it has one, or never lost one.
    pub taken_tree: Option<String>,
    /// The name of its agent (`name_agent`), shown in its robot's tooltip; None until one starts.
    pub agent_name: Option<String>,
    /// Its pull request waits for the user: Harness never merges it by itself (queue.rs `merges_itself`), and the
    /// judge gives it no verdict. Set on the items overnight.rs adds.
    pub no_automerge: bool,
    /// The model it was added with, which triage keeps (`finish_triage`); None lets the triager choose.
    pub fixed_model: Option<String>,
    /// The triager judged its pull request safe to merge without a person reading it, once deklonked and green, and
    /// `automerge_reason` says why. Harness then merges it once its checks pass (queue.rs `merges_itself`).
    pub automerge: bool,
    pub automerge_reason: Option<String>,
    /// Why its worker stopped its automerge (`stop_automerge`), shown with the item; None while it was not stopped,
    /// or once the user turned automerge on again. While set, Harness never merges it by itself.
    pub automerge_stop_reason: Option<String>,
    /// Why the triager found that its work cannot be completed on a GitHub runner, so its worker runs only on the
    /// Mac; None when it can.
    pub github_blocker: Option<String>,
    /// The user edited its brief by hand (`edit_queue_brief`), and no triager has saved a brief since: the next one
    /// keeps their text and fills in only the fields it still needs.
    pub brief_edited: bool,
    /// For a `merged` item, every pull request it cleans up after (queue.rs `add_finishing`); empty for other items
    /// and for `merged` items added before this, which cover `pr_number` only.
    pub merged_prs: Vec<MergedPr>,
    /// When the item left the queue (`archive_queue_item`); None while it is live.
    pub archived_at: Option<String>,
    /// Whether the user discarded it rather than it finishing or failing.
    pub deleted: bool,
    /// The project's quality mode when it was archived: production or prototype.
    pub mode: Option<String>,
    /// The first item of the chain that spawned this one (its own id if nothing did), the item that spawned it,
    /// whether before or after that item's pull request (`before_pr`, `follow_up`), and how (see `set_spawn`).
    pub group_id: Option<i64>,
    pub parent_id: Option<i64>,
    pub spawn_type: Option<String>,
    pub spawn_kind: Option<String>,
    /// The ticket it is nested under (bundles.rs): its lead's worker does it too, on the lead's branch and in its
    /// pull request. None for a ticket nested under nothing, and for a lead.
    pub lead_id: Option<i64>,
    /// Which helper agent of the System project it is (`ROLE_SLACK`, `ROLE_MESSAGING`, `ROLE_ISSUE_REPORT`); None for the user's own.
    pub role: Option<String>,
    /// `json` while its agent runs as `claude -p` (agent.rs), `terminal` while in tmux; None when nothing runs.
    pub agent_kind: Option<String>,
    /// Its JSON agent's folder name, also while it was handed to a terminal ("Back to JSON" resumes it).
    pub agent_folder: Option<String>,
    /// A name of three or four words from the triager, like "add per-day charts"; its branch is made from it.
    pub name: Option<String>,
    /// An agent wrote the item's text (a conversation, a worker, the orchestrator, or Harness for a pull request), so
    /// triage keeps it as the description.
    pub agent_written: bool,
    /// Why it waits for a working tree: "all 4 are in use: …" or "the disk is too full: …" (git.rs `take_slot`).
    pub waiting: Option<String>,
    /// When it started waiting (Unix seconds); the oldest waiter is served first.
    pub waiting_since: Option<i64>,
    /// While triaging, the triager's newest step (`list_queue`); while a worker or conversation runs, what its newest tool call does (`sessions::last_intent`, `list_all_queue`).
    pub step: Option<String>,
    /// A queued item whose worker "do it now" is starting (queue.rs `force_start`); false once it runs or waits for a
    /// working tree.
    pub starting: bool,
    /// While a worker or conversation runs, whether its agent is mid-turn, and whether its last turn asks the user
    /// something (`list_all_queue`).
    pub agent_working: bool,
    pub agent_asking: bool,
    /// While a worker or conversation runs, whether Claude Code is compacting its conversation (`usage::compacting`,
    /// `list_all_queue`); `agent_working` is then true too.
    pub agent_compacting: bool,
    /// Whether that agent runs on a GitHub runner; its robot is then drawn as GitHub's mark (`list_all_queue`).
    pub agent_on_github: bool,
    /// When GitHub ends the job of that agent's current run (Unix seconds): six hours after the run was asked for, so
    /// a little early. None for an agent on this Mac or a run that ended (`list_all_queue`).
    pub agent_github_ends_at: Option<u64>,
    /// While a worker or conversation runs, why its agent has stopped until the user acts (`sessions::blocked_reason`,
    /// `list_all_queue`); None while it works, or while Harness can move it off a usage limit.
    pub agent_blocked: Option<String>,
    /// Its unanswered AskUserQuestion, for the agent pane's question card (`list_all_queue`).
    pub agent_asked: Option<crate::sessions::Asked>,
    /// The tokens its context holds, from its last turn (`list_all_queue`).
    pub agent_tokens: Option<u64>,
    /// The size of its context window in tokens, as Claude Code last reported it (`usage::context_window`).
    pub agent_context_window: Option<u64>,
    /// The live code-quality item (queue.rs `CODE_QUALITY`) this item's pull request waits for before it may merge
    /// (`list_all_queue`).
    pub deklonk: Option<i64>,
    /// Whether its project was in Production when it was added; None for an item added before Harness recorded it.
    pub production: Option<bool>,
    /// The triager's questions while the item is in `clarify`; empty otherwise.
    pub clarify: Vec<crate::sessions::Ask>,
    /// The addresses of the GitHub issue and of the Jira issue it was made from.
    pub issue_url: Option<String>,
    pub jira_url: Option<String>,
    /// Why the issue it was made from could not be marked done when it was completed.
    pub issue_error: Option<String>,
    /// Whether a worker has ever started on it, also one that has stopped since; its branch does not say, as an item for
    /// a pull request is added with one.
    pub worker_started: bool,
    /// Whether `pr_number` has merged and the item waits in review for the user to archive it.
    pub pr_merged: bool,
    /// The branches it worked on before `branch`, oldest first; a pull request from one of them is still its own.
    pub earlier_branches: Vec<String>,
    /// The user pressed merge and its pull request merges once its checks pass: `harness_wait` while Harness waits
    /// for them (prs.rs `wait_to_merge`), `github_auto_merge` for GitHub's auto-merge; kept after the merge.
    pub merge_requested: Option<String>,
    /// Why its pull request merges, or merged, with nothing more from the user (queue.rs `merge_without_user_reason`),
    /// shown as a 🔥; None when the user merges it.
    pub merge_without_user_reason: Option<&'static str>,
}
