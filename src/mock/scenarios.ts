// The fixture sets the mock back end (src/mock/ipc.ts) answers from, one per scenario, picked by `?scenario=` in the
// address of /mock.html: busy-queue (the default), empty, offline, guest: busy-queue as someone invited to two of its chats,
// new-project: busy-queue on a project with no context yet, or many-pull-requests: busy-queue on a project whose
// pull requests cover every state and grouping.
import type { Account, Project, PullRequest, QueueItem, Repo, Session } from "../util";
import type { Entry } from "../log";
import { SLACK_CLAUDE_LOG } from "./slack";
import { OVERFLOW_ISSUE } from "./issues";
import { DARK_MODE_ISSUE } from "./jira";
import { SYSTEM, SYSTEM_ITEMS, SYSTEM_LOGS } from "./system";
import { RULES_UPDATE_LOGS } from "./rulesUpdate";
import { ACCOUNTS, compactedLog, compactingLog, makeItem, makePr, makeProject, makeServer, makeSession } from "./fixtures";
import { NEW_PROJECT_ID, newProject, newProjectPullRequests } from "./newProject";
import { SHOP_PROJECT_ID, shopItems, shopProject, shopPullRequests } from "./manyPullRequests";
import { CHATS, DEVICES, GUEST_ME, guestProjects, OWNER_ME, PEOPLE, type Shared, makeShared } from "./shared";

export type Scenario = {
  name: ScenarioName;
  projects: Project[];
  sessions: Session[];
  // Every live queue item, of every project.
  items: QueueItem[];
  // Each folder's open pull requests and working trees.
  prs: Record<string, PullRequest[]>;
  trees: Record<string, Repo["worktrees"]>;
  tmux: string[];
  // The saved accounts Settings lists, besides the main login.
  accounts: Account[];
  // Each worker's log, by its session id.
  logs: Record<string, Entry[]>;
  // The project the page opens on, saved as the selection before the app loads; null for none.
  selected: string | null;
  // Every command fails, as when the back end cannot be reached.
  offline: boolean;
  // Who the window is, the people invited and the owner's devices.
  shared: Shared;
  // Items finished in each local hour of today, 0 to 23, across all projects.
  closedPerHour: number[];
};

export const SCENARIOS = ["busy-queue", "empty", "offline", "guest", "new-project", "many-pull-requests"] as const;
export type ScenarioName = (typeof SCENARIOS)[number];

// The time every fixture's dates count from; the Playwright checks fix the page's clock to it, so ages do not change.
export const NOW = Date.parse("2026-12-01T12:00:00Z");
const ago = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();

export const HARNESS = "/Users/me/workspace/harness";
const SITE = "/Users/me/workspace/marketing-site-with-a-very-long-folder-name";
const API = "/Users/me/workspace/billing-api";

const projects: Project[] = [
  makeProject("harness", "Harness", {
    project_contexts: [{ path: HARNESS, tmux_session: null }],
    automatic: true,
    production: true,
    queue: 15,
    usage: [12, 30],
    servers: [
      makeServer(1, "harness", "mock-preview", "http://127.0.0.1:8767", { branch: "server-list-branch-titles" }),
      makeServer(2, "harness", "docs", "http://localhost:4321/", { branch: "docs-redesign", running: false }),
      makeServer(3, "harness", "checkout-page", "http://checkout-page-harness.localhost:49817/", { branch: "checkout-form", run_id: "r3", runner_address: "http://localhost:5173/", host_name: "checkout-page-harness" }),
    ],
  }),
  makeProject("site", "Marketing site with a name long enough to need an ellipsis in the sidebar", {
    project_contexts: [{ path: SITE, tmux_session: null }],
    paused: true,
  }),
  makeProject("api", "Billing API", {
    below_line: true,
    project_contexts: [{ path: API, tmux_session: "api-main" }],
    dependabot_prs: true,
    account: "deepseek",
    account_kind: "deepseek",
  }),
  makeProject("old", "Old experiments", { archived: true }),
  SYSTEM,
];

let id = 100;
// The states an item reaches only once a worker has started on it, as these fixtures use them.
const WORKER_STARTED = ["working", "checks", "review", "stopped", "work_failed"];
const item = (over: Partial<QueueItem>) =>
  makeItem({ id: id++, worker_started: WORKER_STARTED.includes(over.state!), project_id: "harness", created_at: ago(90), updated_at: ago(5), category: "feature", size: "medium", model: "opus", ...over });

const working = { agent_kind: "terminal", agent_working: true, worker_pane: "%3", worktree: "/Users/me/harness-harness/worktrees/wt-1" };

const items: QueueItem[] = [
  item({ state: "working", name: "dark-mode-toggle", description: "Add a dark mode switch to Settings", jira_url: DARK_MODE_ISSUE, branch: "dark-mode-toggle", step: "Running npm test", agent_number: 1, agent_name: "plucky-otter", ...working, worker_session_id: "sid-dark-mode-toggle", agent_on_github: true, agent_github_ends_at: NOW / 1000 + (5 * 60 + 12) * 60 }),
  item({
    state: "checks",
    name: "fix-sidebar-overflow",
    description: "Stop long project names from pushing the sidebar wider",
    category: "bug",
    issue_url: OVERFLOW_ISSUE.url,
    branch: "fix-sidebar-overflow",
    pr_number: 42,
    pr_url: "https://github.com/me/harness/pull/42",
    pr_folder: HARNESS,
    step: "Waiting for checks",
    agent_number: 2,
    agent_name: "odd-yak",
    ...working,
    agent_working: false,
    worker_pane: "%4",
    worktree: "/Users/me/harness-harness/worktrees/wt-2",
  }),
  item({ state: "review", name: "retry-on-timeout", description: "Retry GitHub calls that time out", branch: "retry-on-timeout", pr_number: 41, pr_url: "https://github.com/me/harness/pull/41", pr_folder: HARNESS, automerge_stop_reason: "Should a merge that times out be retried too, or only reads?" }),
  item({ state: "queued", kind: "deklonk", name: "deklonk-retry-on-timeout", description: "Deklonk pull request #41", branch: "retry-on-timeout", pr_number: 41, pr_folder: HARNESS, merge_without_user_reason: "code_quality" }),
  item({ state: "review", name: "queue-search", description: "Search the queue by ticket text", branch: "queue-search", pr_number: 43, pr_url: "https://github.com/me/harness/pull/43", pr_folder: HARNESS, merge_without_user_reason: "harness_wait" }),
  item({ state: "review", name: "copy-branch-name", description: "Copy a ticket's branch name from its menu", branch: "copy-branch-name", pr_number: 40, pr_url: "https://github.com/me/harness/pull/40", pr_folder: HARNESS, pr_merged: true, merge_without_user_reason: "github_auto_merge" }),
  item({ state: "triaging", text: "The queue column jumps when an item finishes", step: "Reading src/queue.tsx", description: null, category: null, size: null, model: null }),
  item({ state: "clarify", name: "export-history", description: "Export the queue history as CSV", clarify: [{ question: "Which columns?", header: "Columns", options: [], multiSelect: false }] }),
  item({ state: "queued", name: "keyboard-shortcuts", overlaps: [100], text: "Add keyboard shortcuts for the queue\nWorker location: GitHub", description: "Add keyboard shortcuts for the queue", automerge: true, automerge_reason: "A key handler with tests; nothing visual changes", merge_without_user_reason: "automerge" }),
  item({ state: "queued", name: "overnight-cleanup", description: "Clean up merged branches overnight", github_blocker: "It deletes branches and working trees that are only on this Mac", overnight: true, category: "chore", size: "small" }),
  item({ state: "stopped", name: "nightly-backup", description: "Back up the queue database overnight", overnight: true, category: "chore", size: "small", model: "sonnet" }),
  item({ state: "queued", name: "paused-item", description: "A paused item waits until resumed", paused: true }),
  item({ state: "hold", text: "Rewrite the About dialog\nso it lists every account", description: null }),
  item({ state: "failed", text: "Something the triager could not read", error: "The triager stopped: no answer within 10 minutes", description: null }),
  item({ state: "work_failed", name: "flaky-test", description: "Fix the flaky terminal test", error: "The worker stopped without a report 3 times" }),
  item({ state: "stopped", name: "big-refactor", description: "Split project.tsx into smaller files" }),
  // A conversation whose context filled up: Claude Code is compacting it.
  item({ state: "talking", name: "long-design-talk", description: "Talking about the queue's design", agent_working: true, agent_compacting: true, agent_name: "sly-newt", worker_pane: "json:sly-newt", worker_session_id: "sid-long-design-talk", agent_kind: "json" }),
  item({ state: "talking", name: "chat-about-layout", description: "Talking about the layout", agent_working: false, agent_asking: true, agent_name: "calm-lynx", worker_pane: "%5", agent_kind: "terminal" }),
  // Claude Code is compacting its conversation.
  item({ project_id: "site", state: "working", name: "new-landing-page", description: "Build the new landing page", branch: "new-landing-page", agent_number: 3, agent_name: "brisk-heron", ...working, worker_pane: "%6", agent_compacting: true }),
  // On the DeepSeek account, so its message box turns images off.
  item({ project_id: "api", state: "talking", name: "invoice-rounding", description: "Talking about invoice rounding", agent_working: false, agent_name: "quiet-wren", worker_pane: "%7", worker_session_id: "sid-invoice-rounding", agent_kind: "terminal" }),
];

// A bundle: two tickets nested under keyboard-shortcuts, which its worker does on its branch and in its pull request.
const shortcuts = items.find((i) => i.name === "keyboard-shortcuts")!.id;
items.push(
  item({ state: "queued", name: "shortcut-help", description: "List the queue's keyboard shortcuts in Help", size: "small", lead_id: shortcuts }),
  item({ state: "triaging", text: "Let j and k move between queue items", description: null, category: null, size: null, model: null, lead_id: shortcuts }),
);
// A ticket an earlier bundle's worker left out of its pull request: back in Todo on its own, saying why.
const leftOut = item({ state: "queued", name: "shortcut-cheat-sheet", description: "Print a cheat sheet of the queue's shortcuts", size: "small" });
items.push({ ...leftOut, error: `The bundle's worker could not do it: T${leftOut.id} failed: printing needs a print stylesheet, which the app does not have yet` });
items.push(...SYSTEM_ITEMS);
// Waits for a place on this Mac, so Todo's heading shows the full limits.
items.push(item({ state: "queued", name: "remember-window-size", description: "Open the window at the size it was closed at", size: "small" }));

const prs: Record<string, PullRequest[]> = {
  [HARNESS]: [
    makePr(42, {
      title: "fix: stop long project names from pushing the sidebar wider",
      headRefName: "fix-sidebar-overflow",
      baseRefName: "main",
      url: "https://github.com/me/harness/pull/42",
      mine: true,
      state: "OPEN",
      checks: { state: "pending", failing: [], running: ["test", "lint"] },
      readyToMerge: false,
      lacksScreenshots: true,
    }),
    makePr(41, { title: "feat: retry GitHub calls that time out", headRefName: "retry-on-timeout", baseRefName: "main", url: "https://github.com/me/harness/pull/41", mine: true, state: "OPEN" }),
    // Stacked on #41: a child and a grandchild, which the Work group indents under it.
    makePr(45, { title: "feat: back off between retries", headRefName: "retry-backoff", baseRefName: "retry-on-timeout", url: "https://github.com/me/harness/pull/45", mine: true, state: "OPEN" }),
    makePr(46, { title: "feat: show a retry count", headRefName: "retry-count", baseRefName: "retry-backoff", url: "https://github.com/me/harness/pull/46", mine: true, state: "OPEN" }),
    makePr(39, {
      title: "fix: the terminal loses its scroll position after a resize",
      headRefName: "terminal-scroll",
      baseRefName: "main",
      url: "https://github.com/me/harness/pull/39",
      mine: true,
      state: "OPEN",
      checks: { state: "failed", failing: ["test"], running: [] },
      readyToMerge: false,
    }),
    // Opened in this repository by the marketing site's agent, under my login (an agent may also open one as a bot
    // account): hidden under "Only relevant" here.
    makePr(44, {
      title: "feat: link the landing page from the docs",
      headRefName: "new-landing-page",
      baseRefName: "main",
      url: "https://github.com/me/harness/pull/44",
      mine: true,
      agentProject: "site",
      state: "OPEN",
    }),
  ],
  [API]: [
    makePr(7, { title: "chore(deps): bump serde from 1.0.1 to 1.0.2", headRefName: "dependabot/cargo/serde-1.0.2", url: "https://github.com/me/billing-api/pull/7", dependabot: true, state: "OPEN" }),
  ],
};

const trees: Record<string, Repo["worktrees"]> = {
  [HARNESS]: [
    { path: HARNESS, branch: "main" },
    { path: "/Users/me/harness-harness/worktrees/wt-1", branch: "dark-mode-toggle" },
    { path: "/Users/me/harness-harness/worktrees/wt-2", branch: "fix-sidebar-overflow" },
  ],
};

const sessions: Session[] = [
  makeSession("bridge-api", { name: "api-main", cwd: API, working: true, tmuxSession: "api-main", tmuxPane: "%9", sessionId: "sid-api" }),
];

const closedPerHour = [0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 1, 4, ...Array<number>(12).fill(0)];
const logs = { "sid-dark-mode-toggle": compactedLog, "sid-long-design-talk": compactingLog, "sid-invoice-rounding": SLACK_CLAUDE_LOG, "sid-slack-launch": SLACK_CLAUDE_LOG, ...SYSTEM_LOGS, ...RULES_UPDATE_LOGS };

const busy: Scenario = { name: "busy-queue", projects, sessions, items, prs, trees, tmux: ["api-main"], accounts: ACCOUNTS, logs, selected: "harness", offline: false, shared: makeShared(OWNER_ME, PEOPLE, DEVICES, CHATS), closedPerHour };
const empty: Scenario = { name: "empty", projects: [], sessions: [], items: [], prs: {}, trees: {}, tmux: [], accounts: [], logs: {}, selected: null, offline: false, shared: { ...makeShared(OWNER_ME), relaySetUp: false }, closedPerHour: Array<number>(24).fill(0) };
const offline: Scenario = { ...empty, name: "offline", offline: true };
// The back end answers a guest with only the projects of their chats, and those projects' items (guest.rs).
const reach = guestProjects(CHATS, GUEST_ME.login);
const guest: Scenario = {
  ...busy,
  name: "guest",
  projects: projects.filter((p) => reach.includes(p.id)),
  items: items.filter((i) => reach.includes(i.project_id)),
  shared: makeShared(GUEST_ME, PEOPLE, undefined, CHATS),
};
const fresh: Scenario = {
  ...busy,
  name: "new-project",
  projects: [newProject(), ...projects],
  prs: { ...prs, ...newProjectPullRequests() },
  selected: NEW_PROJECT_ID,
  // No shared chat is open, so the sidebar lists every project.
  shared: makeShared(OWNER_ME, PEOPLE, DEVICES),
};
const manyPullRequests: Scenario = {
  ...busy,
  name: "many-pull-requests",
  projects: [shopProject(), ...projects],
  items: [...items, ...shopItems()],
  prs: { ...prs, ...shopPullRequests() },
  selected: SHOP_PROJECT_ID,
  shared: makeShared(OWNER_ME, PEOPLE, DEVICES),
};
const byName: Record<ScenarioName, Scenario> = { "busy-queue": busy, empty, offline, guest, "new-project": fresh, "many-pull-requests": manyPullRequests };

// The scenario `?scenario=` names in `search` (a page address's query string); busy-queue when it names none or an
// unknown one.
export function scenarioFrom(search: string): Scenario {
  const name = new URLSearchParams(search).get("scenario");
  return byName[SCENARIOS.find((s) => s === name) ?? "busy-queue"];
}
