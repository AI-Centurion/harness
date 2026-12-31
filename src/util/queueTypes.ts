import { type Asked } from "./types";

// An item of a project's queue (queue.rs): the user's text and images, and the brief its triager wrote.
export type QueueItem = {
  id: number;
  project_id: string;
  // "hold": the user is writing what to change; "failed": the triager stopped, `error` says why;
  // "working": a worker (its own Claude Code in tmux pane `worker_pane`) is doing the brief;
  // "work_failed": its worker failed to start or stopped without a report too often, `error` says why;
  // "stopped": the user ended its worker; "checks": its pull request is open and its worker is kept while the checks run;
  // "review": its pull request is open and its checks passed; its worker is closed, and it waits for the merge;
  // "talking": a conversation from the Chat button, never in the queue;
  // "clarify": the triager found it unclear (questions in `clarify`), or a worker reported "brief wrong" (`clarify` empty,
  // report in `worker_report`); nothing starts until a conversation with the user settles it.
  state: "triaging" | "clarify" | "queued" | "hold" | "failed" | "working" | "checks" | "review" | "work_failed" | "stopped" | "talking";
  text: string;
  images: string[];
  // The triager's questions while in "clarify"; empty otherwise.
  clarify: Asked["questions"];
  // The triager's short name, like "add per-day charts"; its branch is made from it. Null for items triaged before it.
  name: string | null;
  description: string | null;
  persona: string | null;
  model: string | null;
  model_reason: string | null;
  // The triager judged its pull request safe to merge without a person reading it once deklonked and green, and why.
  // Harness then merges it once its checks pass.
  automerge: boolean;
  automerge_reason: string | null;
  // Why its worker stopped its automerge (`harness-command automerge stop`), shown with the item; null while it was
  // not stopped, or once the user turned automerge on again.
  automerge_stop_reason: string | null;
  // Why its pull request merges, or merged, with nothing more from the user, shown as a 🔥 (queue.rs
  // `merge_without_user_reason`): automerge is on, it is a code-quality ticket, the user pressed merge and Harness
  // waits for the checks, or the user turned on GitHub's auto-merge. Null when the user still merges it.
  merge_without_user_reason: MergeWithoutUserReason | null;
  // Why the triager found that its work cannot be completed on a GitHub runner, so only the Mac can be chosen.
  github_blocker: string | null;
  size: string | null;
  // For a queued item: the running items whose briefs change the same part of a file (queue.rs `fill_overlaps`).
  overlaps: number[];
  note: string | null;
  error: string | null;
  updated_at: string;
  // While triaging, what the triager is doing; while a worker or conversation runs, its newest tool call's description.
  step: string | null;
  // A queued item whose worker Do it now is starting: shown under In progress until the worker runs or waits for a tree.
  starting: boolean;
  // While a worker or conversation runs: whether its agent is mid-turn, and whether its last turn asks the user something.
  agent_working: boolean;
  agent_asking: boolean;
  // While a worker or conversation runs: whether Claude Code is compacting its conversation; agent_working is then true.
  agent_compacting: boolean;
  // Why its agent has stopped until the user acts: a question, a prompt, a usage limit Harness cannot move it off, or
  // another failed turn. Null otherwise.
  agent_blocked: string | null;
  // Its unanswered AskUserQuestion, for the agent pane's question card.
  agent_asked: Asked | null;
  // The tokens its context holds, from its last turn.
  agent_tokens: number | null;
  // The size of its context window in tokens, as Claude Code last reported it; null until it has.
  agent_context_window: number | null;
  worker_pane: string | null;
  // While its worker's pane runs, the worker's number, shown on its robot; null otherwise and for conversations.
  agent_number?: number | null;
  // Its agent's name, given when its first agent starts and kept for good (names.rs); shown in its robot's tooltip.
  agent_name?: string | null;
  // Whether its agent runs on a GitHub runner, shown as GitHub's mark in place of its robot.
  agent_on_github?: boolean;
  // When GitHub ends that agent's job (Unix seconds), six hours after its run was asked for; null on this Mac or once
  // the run ended.
  agent_github_ends_at?: number | null;
  // Whether its pull request has merged and it waits in review for the user to archive it.
  pr_merged?: boolean;
  // How its agent runs now, `json` (without a terminal) or `terminal`, and its JSON agent's folder, kept while it
  // runs in a terminal; null when nothing runs.
  agent_kind: string | null;
  agent_folder: string | null;
  // Which helper agent of the System project it is (`slack`, `issue-report`); null for the user's own.
  role?: string | null;
  worker_session_id: string | null;
  branch: string | null;
  // The branches it worked on before `branch`; a pull request from one of them is still its own.
  earlier_branches: string[];
  // Whether a worker has ever started on it, also one that has stopped since.
  worker_started: boolean;
  worktree: string | null;
  // What the last worker wrote when it stopped without finishing, until the triager rewrites the brief.
  worker_report: string | null;
  // The item's pull request, while its checks run.
  pr_number: number | null;
  pr_url: string | null;
  pr_folder: string | null;
  // The addresses of the GitHub and the Jira issue it was made from; null or missing for an item without one.
  issue_url?: string | null;
  jira_url?: string | null;
  // Why its issue could not be marked done when it completed.
  issue_error?: string | null;
  // From the triager; null for items triaged before it said.
  category: "bug" | "feature" | "chore" | null;
  // The first line of the conversation that added the item without the user (a cleanup chore); null for the rest.
  added_by: string | null;
  // Starts only between 1 and 4 am, while no item that is not overnight is in progress in any project (queue.rs `to_start`).
  overnight: boolean;
  // Paused by the user: does not start until resumed; items below it still start (queue.rs `to_start`).
  paused: boolean;
  created_at: string;
  kind: string | null;
  // The pull requests a conflict item resolves, or the one a code-quality item works on.
  merged_prs: { number: number; branch: string }[];
  // The live code-quality item this item's pull request waits for before it may merge (queue.rs `list_all`).
  deklonk: number | null;
  // Whether its project was in Production when it was added; null for an item added before Harness recorded it.
  production: boolean | null;
  // When it left the queue (finished, failed or discarded); null while it is live.
  archived_at: string | null;
  // Whether the user discarded it.
  deleted: boolean;
  // The project's quality mode when it was archived.
  mode: "production" | "prototype" | null;
  // The first item of the chain that spawned it (its own id if nothing did), the item that spawned it, whether
  // that item had opened its pull request then, and how it was spawned (db.rs `set_spawn`).
  group_id: number | null;
  parent_id: number | null;
  spawn_type: "before_pr" | "follow_up" | null;
  spawn_kind: string | null;
  // The ticket it is nested under: its lead's worker does it too, on the lead's branch and in its pull request.
  lead_id: number | null;
  // Why it waits for a working tree ("all 4 are in use: …" or "the disk is too full: …"), and since when (Unix
  // seconds); null while it does not wait (git.rs `take_slot`).
  waiting: string | null;
  waiting_since: number | null;
};

export type MergeWithoutUserReason = "automerge" | "code_quality" | "harness_wait" | "github_auto_merge";

// A working queue item as the Agents panel lists it: `label` names its project.
export type Worker = QueueItem & { label: string };

export type QueueCall = (cmd: string, args: Record<string, unknown>) => Promise<boolean>;

// The commands running on the queue: on each item, by its id, and whether one runs on the project itself.
export type QueueBusy = { items: ReadonlyMap<number, string>; project: boolean };

// The limits that keep a project's queued items from starting (queue.rs `FullLimits`), each as [in use, allowed]; null
// for one with room.
export type FullLimits = { agents: [number, number] | null; wip: [number, number] | null; trees: [number, number] | null };

// An archived item's times in seconds and the user's actions on it, from its events (db.rs `times`).
export type Times = {
  total: number;
  queued: number;
  working: number;
  waiting: number;
  conflict: number;
  questions: number[];
  checks: number;
  checks_runs: number;
  checks_failed: number;
  fixing: number;
  touches: Record<string, number>;
};
// `spawned`: on a group's first item, how many items the group spawned before its pull request and after it.
// `usage`: tokens and time mid-turn summed over its triager, worker and conversation sessions (db.rs `item_usage`).
export type Usage = { models: string[]; input: number; output: number; cache_read: number; cache_write: number; agent_secs: number; sessions: number };
// An archived item a queue item link points at, and whether it was discarded.
export type ArchiveTarget = { id: number; deleted: boolean };

// `times_line`, `usage_line`: the item's times and usage as the archive shows them; `group_times_line`, `group_usage_line`:
// on a group's first item, the same for the group's items added together (db.rs `times_line`, `usage_line`).
export type ArchivedItem = QueueItem & {
  times: Times;
  spawned: { before_pr?: number; follow_up?: number };
  usage: Usage;
  times_line: string;
  usage_line: string;
  group_times_line?: string;
  group_usage_line?: string;
};

export type ToolCount = { tool: string; program: string; calls: number; items: number };

// The sidebar row of the ticket open in the middle pane: an agent's row by its item id, or a pull request's row by its
// number and folder; neither when the ticket has no row.
export type OpenTicketRow = { worker?: number; pr?: { number: number; cwd: string } };
