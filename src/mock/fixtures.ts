// Builders for what the back end returns, shaped as the Rust commands return them (db.rs `Project`, `QueueItem`;
// sessions.rs `Session`; the pull request JSON of commands/prs.rs). The mock back end (src/mock/scenarios.ts) and the
// vitest tests build their data from these; each takes the fields that differ from the defaults.
import type { PullRequestDiff } from "../diff";
import type { Entry } from "../log";
import type { Account, Project, PullRequest, QueueItem, Server, Session } from "../util";

export const makeProject = (id: string, name: string, over: Partial<Project> = {}): Project => ({
  id,
  name,
  archived: false,
  hidden: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [{ path: `/${id}`, tmux_session: null }],
  files: [],
  account: null,
  account_kind: "claude",
  automatic: false,
  paused: false,
  below_line: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  pr_visibility: {},
  usage: null,
  queue: 0,
  servers: [],
  ...over,
});

// A user-facing server of project `project` an agent left running, in its folder under ~/harness-harness/servers (servers.rs).
export const makeServer = (id: number, project: string, name: string, url: string, over: Partial<Server> = {}): Server => ({
  id,
  project_id: project,
  name,
  url,
  pid: 1000 + id,
  folder: `/Users/me/harness-harness/servers/${project}/${name}`,
  branch: null,
  started_at: "2026-12-01T11:00:00Z",
  user_facing: true,
  database: null,
  item_id: null,
  running: true,
  run_id: null,
  runner_address: null,
  host_name: null,
  ...over,
});

// The saved accounts Settings lists: a Claude account and a DeepSeek one.
export const ACCOUNTS: Account[] = [
  { name: "work", kind: "claude" },
  { name: "deepseek", kind: "deepseek" },
];

export const makeSession = (bridge: string, over: Partial<Session> = {}): Session => ({
  pid: 1,
  bridgeSessionId: bridge,
  name: null,
  cwd: `/cwd-${bridge}`,
  working: false,
  asking: false,
  blocked: null,
  sessionId: `sid-${bridge}`,
  tmuxSession: null,
  tmuxPane: null,
  fable: false,
  ...over,
});

export const makeItem = (over: Partial<QueueItem> = {}): QueueItem => ({
  id: 7,
  project_id: "p",
  state: "queued",
  text: "Do the thing\nmore",
  images: [],
  clarify: [],
  name: null,
  description: null,
  persona: null,
  model: null,
  model_reason: null,
  automerge: false,
  automerge_reason: null,
  merge_without_user_reason: null,
  github_blocker: null,
  size: null,
  overlaps: [],
  note: null,
  error: null,
  updated_at: "",
  step: null,
  starting: false,
  agent_working: false,
  agent_asking: false,
  agent_compacting: false,
  agent_blocked: null,
  agent_asked: null,
  agent_tokens: null,
  agent_context_window: null,
  worker_pane: null,
  agent_kind: null,
  agent_folder: null,
  worker_session_id: null,
  branch: null,
  earlier_branches: [],
  worker_started: false,
  worktree: null,
  worker_report: null,
  pr_number: null,
  pr_url: null,
  pr_folder: null,
  category: null,
  added_by: null,
  overnight: false,
  paused: false,
  created_at: "",
  kind: null,
  merged_prs: [],
  deklonk: null,
  production: null,
  archived_at: null,
  deleted: false,
  mode: null,
  group_id: null,
  parent_id: null,
  spawn_type: null,
  spawn_kind: null,
  lead_id: null,
  waiting: null,
  waiting_since: null,
  ...over,
});

export const makePr = (number: number, over: Partial<PullRequest> = {}): PullRequest => ({
  number,
  title: `PR ${number}`,
  headRefName: `branch-${number}`,
  url: `https://github.com/o/r/pull/${number}`,
  checks: { state: "passed", failing: [] },
  readyToMerge: true,
  involved: true,
  ...over,
});

// Forty steps of a worker's reading, each its text and a Read call: with them its log runs past the 30 messages a
// log opens on, so scrolling it up loads the rest.
const readingSteps: Entry[] = Array.from({ length: 40 }, (_, i): Entry[] => [
  { key: `step${i}:0`, time: `2026-12-01T10:${String(i).padStart(2, "0")}:01Z`, kind: "text", text: `Step ${i + 1}: reading part ${i + 1} of Settings.` },
  { key: `read${i}:0`, time: `2026-12-01T10:${String(i).padStart(2, "0")}:02Z`, kind: "tool", name: "Read", arg: `src/settings/part${i + 1}.tsx`, result: "ok" },
]).flat();

// A worker's log (sessions.rs `transcript_log`) through a compaction: the turns before it stay, with a divider where
// Claude Code compacted the conversation and the agent went on from a summary of them.
export const compactedLog: Entry[] = [
  { key: "task:0", time: "2026-12-01T10:00:00Z", kind: "task", text: "Add a dark mode switch to Settings", auto: true },
  ...readingSteps,
  { key: "s1:0", time: "2026-12-01T10:00:05Z", kind: "text", text: "Reading how Settings stores its options." },
  { key: "r1:0", time: "2026-12-01T10:00:06Z", kind: "tool", name: "Read", arg: "src/settings.tsx" },
  { key: "s2:0", time: "2026-12-01T10:40:00Z", kind: "text", text: "The switch is in; the theme follows it on every page." },
  { key: "m1:0", time: "2026-12-01T10:41:00Z", kind: "message", text: "Make the switch remember its setting." },
  { key: "m2:0", time: "2026-12-01T10:50:00Z", kind: "message", text: "Checks failed: lint.\n\nYour pull request's lint job failed. Fix it on the same branch and push.", auto: true },
  { key: "boundary", time: "2026-12-01T11:20:00Z", kind: "compacted" },
  { key: "s3:0", time: "2026-12-01T11:20:10Z", kind: "text", text: "Running the tests again after the compaction." },
  { key: "b1:0", time: "2026-12-01T11:20:12Z", kind: "tool", name: "Bash", arg: "npm test" },
];

// A conversation's log (sessions.rs `transcript_log`) while Claude Code compacts it: the agent's last reply, and no
// divider yet; it comes when the compaction ends.
export const compactingLog: Entry[] = [
  { key: "c1:0", time: "2026-12-01T09:00:00Z", kind: "message", text: "How should the queue order its items?" },
  { key: "c2:0", time: "2026-12-01T09:00:20Z", kind: "text", text: "By state first, then by when each was added." },
  { key: "c3:0", time: "2026-12-01T09:05:00Z", kind: "message", text: "/compact" },
];

type DiffFile = PullRequestDiff["files"][number];

// An added file of 125 lines, drawn up to its first `drawn` lines (one is the hunk header); the rest count as `left`, as
// src-tauri/src/git.rs `parse_diff` leaves out the lines past its caps. Undrawn, it is the whole file
// (`pull_request_file_diff`).
export const makeCappedFile = (drawn?: number): DiffFile => {
  const lines: DiffFile["lines"] = [{ kind: "hunk", text: "@@ -0,0 +1,125 @@" }];
  for (let n = 1; n <= 125; n++) lines.push({ kind: "add", text: `+export const field${n} = "field_${n}";`, new: n });
  const shown = lines.slice(0, drawn);
  return { path: "src/generated/schema.ts", from: "src/generated/schema.ts", status: "added", binary: false, add: 125, del: 0, lines: shown, left: lines.length - shown.length };
};

// The pull request page's view of `pr` (commands/prs.rs `pull_request_diff`): open, mergeable, with a changed file, an
// added one drawn in part and a changed image.
export const makePrDiff = (pr: PullRequest, over: Partial<PullRequestDiff> = {}): PullRequestDiff => ({
  number: pr.number,
  title: pr.title,
  headRefName: pr.headRefName,
  headRefOid: pr.headRefOid ?? "0000000",
  baseRefName: pr.baseRefName ?? "main",
  url: pr.url,
  state: pr.state ?? "OPEN",
  isDraft: false,
  mergeable: "MERGEABLE",
  mergeStateStatus: "CLEAN",
  autoMergeRequest: null,
  autoMergeAllowed: true,
  reviewRequested: false,
  mine: pr.mine ?? false,
  createdAt: "2026-12-01T10:00:00Z",
  author: { login: "me" },
  reviewers: [],
  checks: pr.checks,
  body: "",
  files: [
    {
      path: "src/app.ts",
      from: "src/app.ts",
      status: "",
      binary: false,
      add: 1,
      del: 1,
      left: 0,
      lines: [
        { kind: "hunk", text: "@@ -1,2 +1,2 @@" },
        { kind: "del", text: "const x = 1;", old: 1 },
        { kind: "add", text: "const x = 2;", new: 1 },
        { kind: "ctx", text: "export { x };", old: 2, new: 2 },
      ],
    },
    makeCappedFile(6),
    { path: "docs/logo.png", from: "docs/logo.png", status: "", binary: true, add: 0, del: 0, left: 0, lines: [] },
  ],
  commits: [],
  ...over,
});

// An agent's Raw prompt tab (worker_files.rs `raw_prompt`): its first request before and after the proxy trimmed it.
export const RAW_PROMPT = [
  "## First request, before and after trimming",
  "",
  "Before: 48210 bytes · After: 39876 bytes · Cut: 8334 bytes",
  "",
  "```diff",
  " === system 1 ===",
  " You are Claude Code, Anthropic's official CLI for Claude.",
  "-# Memory",
  "-You have a persistent, file-based memory system.",
  " # Tone and style",
  "…",
  " === user message 1 ===",
  "-<system-reminder>",
  "-Attribution for git commits you create:",
  "-</system-reminder>",
  " Add a dark mode toggle to the settings page.",
  "…",
  " === tools ===",
  "-Agent",
  " Bash",
  " Edit",
  "```",
].join("\n");
