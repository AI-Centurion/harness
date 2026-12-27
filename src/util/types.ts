export type Project = {
  id: string;
  name: string;
  archived: boolean;
  // Kept out of the sidebar and every project picker: the System project every helper agent runs in,
  // unless Settings' Show system project is on.
  hidden: boolean;
  created_at: string;
  updated_at: string;
  session_ids: string[];
  project_contexts: Folder[];
  // Files the user added under Important files, in the order added.
  files: string[];
  // The saved account its sessions start under while Automatic is off; null for the main login.
  account: string | null;
  // What `account` signs in to; "claude" for the main login.
  account_kind: AccountKind;
  // On Automatic: its own switch in the project menu if flipped, else the one in Settings.
  automatic: boolean;
  // Its workers start with the Production rules; the 💪 on the project heading.
  production: boolean;
  // Dependabot's open pull requests count among the ones that concern the user: listed and counted when ready.
  dependabot_prs: boolean;
  // Folder paths whose own choice overrides `dependabot_prs` for that repository.
  dependabot_overrides: Record<string, boolean>;
  // Which of each repository's pull requests its list shows, by folder path; a folder not in it shows the relevant ones.
  pr_visibility: Record<string, PrVisibility>;
  // Its estimated percent of its Claude account's 5-hour and weekly limits; null when it has used none.
  usage: [number, number] | null;
  // Items waiting under Todo, Clarify or Overnight; not those in review or In progress.
  queue: number;
  // Its queue is paused: no new item starts. The sidebar shows a pause icon before its name.
  paused: boolean;
  // It is below the agent work line in the sidebar: none of its items start.
  below_line: boolean;
  // The servers its agents started with `harness server`, each on its own copy of a working tree.
  servers: Server[];
};

// A server an agent left running for the user to look at (servers.rs). `running` is false once its process has ended;
// its folder stays until the user deletes it.
export type Server = {
  id: number;
  project_id: string;
  name: string;
  url: string;
  pid: number;
  folder: string;
  branch: string | null;
  database: string | null;
  started_at: string;
  user_facing: boolean;
  item_id: number | null;
  running: boolean;
  // For a server on a GitHub runner: the run, its address there, and the name before `.localhost` it opens at on this Mac.
  run_id: string | null;
  runner_address: string | null;
  host_name: string | null;
};

// A saved account signs in to Claude with a token, or to DeepSeek with an API key.
export type AccountKind = "claude" | "deepseek";
export type Account = { name: string; kind: AccountKind };

// Whether Dependabot's pull requests in the repository at `cwd` count: that folder's override, else the project's switch.
export const showsDependabot = (p: Project, cwd: string) => p.dependabot_overrides[cwd] ?? p.dependabot_prs;

// Which of a repository's pull requests a project lists: the ones that concern the user (with "Show all" for the rest),
// none of them, or all of them. Only relevant ones count as ready to merge, and none in a repository set to "none".
export type PrVisibility = "relevant" | "none" | "all";

// The choice for the repository at `cwd`; "relevant" when the project has none for it.
export const prVisibility = (p: Project, cwd: string): PrVisibility => p.pr_visibility[cwd] ?? "relevant";

// A folder added to a project, with the tmux session an older version of the app last started in it (it may have ended).
export type Folder = { path: string; tmux_session: string | null };

// A Claude Code session on this computer with Remote Control on.
export type Session = {
  pid: number;
  bridgeSessionId: string | null;
  name: string | null;
  cwd: string;
  working: boolean;
  // Waiting on the user: an unanswered AskUserQuestion, or an idle reply ending in a question.
  asking: boolean;
  asked?: Asked | null;
  // Why it has stopped until the user acts (a question, a prompt or a failed turn); null while it works or is done.
  blocked?: string | null;
  sessionId: string | null;
  // The tmux session Claude Code runs in, or null when it is not inside tmux.
  tmuxSession: string | null;
  // Claude Code's own tmux pane (`%<number>`), where "Request changes" types; null outside tmux.
  tmuxPane: string | null;
  fable: boolean;
  cold?: Cold | null;
};

// Set when a session has been idle longer than its prompt cache lasts (an hour) with more than 100,000 tokens of
// context: its next message re-sends all of them at the price of writing the cache again.
export type Cold = { minutes: number; tokens: number };

// An unanswered AskUserQuestion (sessions.rs `Asked`): when it was asked, and its questions with their choices.
// `screen`: a dialog Claude Code shows in its terminal instead, with one question and no time.
export type Asked = {
  time: string;
  questions: { question: string; header: string; options: { label: string; description: string }[]; multiSelect: boolean }[];
  screen?: boolean;
};

// A line under a project: the project itself (`project`), which holds its folders, workers and pull requests; a
// session an older version of the app started in one of its folders (`old`), while it runs; or a hand-linked
// session. `tmux` is the tmux session its terminal attaches to, if one is running. `cwds`
// are the folders whose pull requests stand for the row.
export type Row = { key: string; project?: true; old?: Folder; session?: Session; tmux: string | null; cwds: string[] };

// What `setup_check` returns: each thing Harness needs on the Mac, and whether some of it was installed after the app
// started, so the app can run it only after a restart.
// `backup`: whether backups to GitHub are on, null until the user answers the setup page's offer.
export type SetupCheck = { items: { name: string; found: boolean }[]; restart: boolean; backup?: boolean | null };

// `github`: `owner/name` of its `origin` remote, lowercased; null without one, missing from an older back end.
export type Repo = { worktrees: { path: string; branch: string | null }[]; branches: { name: string }[]; github?: string | null };

// Why GitHub blocks a merge: an unmet branch rule, a `gh` login that may lack the `workflow` scope, or a reason not known.
export type MergeBlock = "rule" | "workflow_scope" | "unknown";

export type PullRequest = {
  number: number;
  title: string;
  headRefName: string;
  // Missing from lists stored by an older version of the app.
  baseRefName?: string;
  // Both missing from lists stored by an older version of the app.
  headRefOid?: string;
  // Whether my GitHub login opened it; false for one a Harness agent opened as a bot account (see `agentProject`).
  mine?: boolean;
  url: string;
  // OPEN, or MERGED for one merged into the branch of a listed open pull request; missing from older lists.
  state?: string;
  // `running` names every check still running, even when `state` is "failed"; missing from lists
  // stored by an older version of the app.
  checks: { state: "pending" | "passed" | "failed" | "none"; failing: string[]; running?: string[] };
  // Whether my GitHub login opened, reviewed or was asked to review it; missing from lists stored by an older version
  // of the app, then counted as involved until the first fetch.
  involved?: boolean;
  // Whether Dependabot opened it; missing from lists stored by an older version of the app.
  dependabot?: boolean;
  // The id of the project whose Harness agent opened it; missing when none did. Agents open pull requests under my
  // login or under a bot account, so neither `mine` nor `involved` tells them apart; this field alone does.
  agentProject?: string;
  // Whether a review is asked of my login or I have reviewed it; missing like `involved`, then no icon shows.
  reviewer?: boolean;
  // Whether a review is asked of someone but me and not given yet; missing from older lists.
  awaitingReview?: boolean;
  // Both missing from lists stored by an older version of the app. mergeable: MERGEABLE, CONFLICTING or UNKNOWN.
  isDraft?: boolean;
  mergeable?: string;
  // BLOCKED: GitHub reports the merge as blocked, for the reason in `mergeBlock`; missing from older lists.
  mergeStateStatus?: string;
  // Why a BLOCKED one cannot merge (harness-core merge_block.rs); null for any other state, missing from older lists.
  mergeBlock?: MergeBlock | null;
  // Set by the backend from the queue as it was at the fetch (queue.rs `ready_to_merge`); missing from lists stored by
  // an older version of the app, which count as not ready until the next fetch.
  readyToMerge?: boolean;
  // Whether Harness holds its merge back because it changes the interface and its description shows no picture of it and
  // gives no valid reason (queue/screenshot_hold.rs); only in a Production project, missing from older lists.
  lacksScreenshots?: boolean;
  // The paths it changes, at most 100; missing from merged ones and from lists stored by an older version of the app.
  files?: string[];
};

// The open pull requests a merge's clean-up found in conflict with their base branch (git.rs `update_open`); the others
// it updated itself.
export type Conflict = { number: number; title: string; headRefName: string; baseRefName: string };
