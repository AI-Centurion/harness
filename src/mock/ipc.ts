// The mock back end: answers the commands the UI sends to Tauri with a scenario's fixtures (src/mock/scenarios.ts),
// so the UI runs in a browser. A command with no answer here logs a warning and returns null, so a missing fixture
// shows in the console and does not stop the page.
import type { Channel, InvokeArgs } from "@tauri-apps/api/core";
import { makeCappedFile } from "./fixtures";
import { README_TEXT } from "./markdownDocument";
import { rawPromptAnswer } from "./rawPrompt";
import type { Entry } from "../log";
import type { QueueItem } from "../util";
import type { LogPage } from "../logPage";
import { HARNESS, NOW, type Scenario } from "./scenarios";
import { NEW_PROJECT_ID, newProjectAnswers } from "./newProject";
import { sharedAnswers } from "./shared";
import { followAnswers } from "./follow";
import { globalMetrics } from "./globalMetrics";
import { qualityAnswers } from "./codeQuality";
import { PERSONAS } from "./personas";
import { googleAnswers } from "./google";
import { inboxAnswersWith } from "./inbox";
import { attachmentStateAnswers, attachmentStateFrom } from "./attachmentStates";
import { slackAnswers } from "./slack";
import { commentAnswers } from "./comments";
import { issueAnswers } from "./issues";
import { jiraAnswers } from "./jira";
import { githubAppAnswers } from "./githubApp";
import { mainTokenAnswers } from "./mainToken";
import { systemAnswers } from "./system";
import { rulesUpdateAnswers } from "./rulesUpdate";
import { promptSizeAnswers } from "./promptSize";
import { pullRequestPageAnswers } from "./pullRequestPage";
import { RELEASE_HISTORY } from "./releases";
import { timerAnswers } from "./timers";
import { githubRunAnswers } from "./githubRuns";
import { backgroundCommandAnswers } from "./backgroundCommands";
import { workerLocation } from "../util/workerLocation";
import { fileAnswers } from "./files";
import { backupAnswers } from "./backup";
import { MEMORY_WARNING } from "./memoryWarning";
import { archivedItems } from "./archive";
import { accountUsageAnswers } from "./accountUsage";
// Not from ../util, which would load the transport before mock/main.tsx has set up the mock.
import { type WorkerLocation, withWorkerLocation } from "../util/workerLocation";

type Args = Record<string, unknown>;
type Answer = (args: Args) => unknown;

// What every command answers with when the scenario is offline.
export const OFFLINE_ERROR = "Harness's back end is not answering";

// What a mock terminal shows: a prompt, a coloured line and a cursor, as a Claude Code pane in tmux starts.
export const TERMINAL_OUTPUT = [
  "\x1b[1;36m✻ Welcome to Claude Code\x1b[0m\r\n",
  "\r\n\x1b[2m> \x1b[0mRun the tests and fix what fails\r\n",
  "\r\n\x1b[32m●\x1b[0m Bash(npm test)\r\n  \x1b[2m⎿  Tests: 412 passed\x1b[0m\r\n",
  "\r\n\x1b[32m●\x1b[0m All tests pass.\r\n\r\n\x1b[2m> \x1b[0m",
];
export const TERMINAL_TICK_MS = 300;

const encoder = new TextEncoder();

// The messages a page holds, as sessions.rs PAGE_MESSAGES.
const PAGE_MESSAGES = 30;
const isMessage = (e: Entry) => e.kind === "task" || e.kind === "message" || e.kind === "text";

// The page of `log` that sessions.rs `transcript_log` reads, with entry indexes for byte offsets: the entries after
// `after`, or the PAGE_MESSAGES messages before `before` or the end and the calls between them.
export function logPage(log: Entry[], before: unknown, after: unknown): LogPage {
  if (typeof after === "number" && after <= log.length) return { entries: log.slice(after), start: after, end: log.length, running: null, unknown: [] };
  const end = typeof before === "number" ? Math.min(before, log.length) : log.length;
  let start = end;
  for (let messages = 0; start > 0 && messages < PAGE_MESSAGES; ) if (isMessage(log[--start])) messages++;
  if (!log.slice(0, start).some(isMessage)) start = 0;
  const page = { entries: log.slice(start, end), start, end };
  return typeof before === "number" ? page : { ...page, running: null, unknown: [] };
}

// Sends TERMINAL_OUTPUT to `output` one chunk per tick, as a running terminal streams it.
function streamTerminal(output: Channel<ArrayBuffer>) {
  TERMINAL_OUTPUT.forEach((chunk, i) => setTimeout(() => output.onmessage(encoder.encode(chunk).buffer as ArrayBuffer), (i + 1) * TERMINAL_TICK_MS));
}

// Messaging is on for a few GitHub users only (src-tauri/src/feature_flags.rs); here with `?messaging`, or
// `?attachments=`, which opens a text chat (attachmentStates.ts).
const ATTACHMENT_STATE = attachmentStateFrom(location.search);
const MESSAGING_ON = new URLSearchParams(location.search).has("messaging") || ATTACHMENT_STATE !== null;

const settings = {
  rules: "",
  folders_location: "/Users/me/workspace",
  notify_mac: true,
  auto_update: true,
  keep_awake: false,
  chimes: true,
  show_shortcuts: true,
  show_system_project: false,
  overnight_enabled: true,
  overnight_threshold: 70,
  sharing: true,
  agents_at_once: 4,
  working_trees_total: 8,
  ram_gb: 32,
  free_disk_gb: 120,
  recommended_agents: 8,
  recommended_trees: 16,
  automatic: true,
  trim_prompts: true,
  // With `?theme=light` and the like, the app opens in that theme.
  theme: new URLSearchParams(location.search).get("theme") ?? "dark",
  default_rules: "",
  production_rules: "",
  personas: { personas: PERSONAS, newer: {} },
  default_personas: PERSONAS,
  plugins: { org: ["security-review@acme"], yours: ["playwright@claude-plugins-official"], allowed: { worker: ["playwright@claude-plugins-official"] } },
};

// What the Add project context dialog offers: the repositories `gh` suggests, and the folders in the folders location.
export const REPO_SUGGESTIONS = ["acme/widgets", "acme/gadgets", "acme/billing-api", "acme/harness", "other/notes"];
const FOLDERS = ["harness", "billing-api", "widgets", "notes", "sketches"];
// The folder the Mac's folder picker returns.
export const PICKED_FOLDER = "/Users/me/Desktop/sketchbook";

// Puts `path` on project `id`'s context, once, as the back end does; the next list_projects shows it.
function addProjectContext(s: Scenario, a: Args) {
  const project = s.projects.find((p) => p.id === a.id);
  if (!project) throw `no project ${a.id}`;
  const path = a.path as string;
  // A Dependabot choice equal to the project's own switch drops the folder's override, as the back end does.
  if (typeof a.dependabot === "boolean") {
    const { [path]: _, ...others } = project.dependabot_overrides;
    project.dependabot_overrides = a.dependabot === project.dependabot_prs ? others : { ...others, [path]: a.dependabot };
  }
  if (project.project_contexts.some((c) => c.path === path)) return false;
  project.project_contexts.push({ path, tmux_session: null });
  return true;
}

// Puts the projects in the order `ids`, those in `below` under the agent work line, as reorder_projects does.
function reorderProjects(s: Scenario, a: Args) {
  const below = a.below as string[];
  const order = (a.ids as string[]).map((id) => ({ ...s.projects.find((p) => p.id === id)!, below_line: below.includes(id) }));
  s.projects = [...order, ...s.projects.filter((p) => p.archived)];
}

// Where the Mac keeps images added to messages; markdown.tsx shows a message's lines under it as images.
export const ATTACHMENTS = "/Users/me/Library/Application Support/dev.harness.desktop/attachments";

// Each Claude account's switch threshold, the main login's included, 95 where none was set, as the back end lists them.
function thresholds(s: Scenario, set: Map<string, number>) {
  const names = ["@main", ...s.accounts.filter((a) => a.kind === "claude").map((a) => a.name)];
  return Object.fromEntries(names.map((n) => [n, set.get(n) ?? 95]));
}

// The limits that are full for project `project` (queue.rs `full_limits`): every one, while it has a queued item that
// could start on this Mac, so the Todo heading shows each sad panda; none otherwise.
function fullLimits(s: Scenario, project: unknown) {
  const p = s.projects.find((p) => p.id === project);
  const stopped = !!p && (p.paused || p.below_line);
  const waits = !stopped && s.items.some((i) => i.project_id === project && i.state === "queued" && !i.lead_id && !i.paused && !i.overnight && workerLocation(i.text) === "Mac");
  return waits ? { agents: [4, 4], wip: [1, 1], trees: [4, 4] } : { agents: null, wip: null, trees: null };
}

// The answers about a project's queue: its items, whether it is paused and what holds its workers back.
function queueAnswers(s: Scenario): Record<string, Answer> {
  return {
    // Without its conversations, as the back end lists a queue (db::queue_items).
    list_queue: (a) => s.items.filter((i) => i.project_id === a.project && i.state !== "talking"),
    list_all_queue: () => s.items,
    queue_ahead: (a) => {
      const p = s.projects.find((p) => p.id === a.project);
      return p?.below_line && !p.paused ? "below_line" : null;
    },
    queue_paused: (a) => !!s.projects.find((p) => p.id === a.project)?.paused,
    set_queue_paused: (a) => void (s.projects = s.projects.map((p) => (p.id === a.project ? { ...p, paused: a.on as boolean } : p))),
    queue_working_limit: () => [s.items.filter((i) => i.state === "working").length, 4],
    queue_full_limits: (a) => fullLimits(s, a.project),
  };
}

// The answers about one queue item: its prompt, brief, settings and lead, and the archived items.
function itemAnswers(s: Scenario): Record<string, Answer> {
  // Briefs the user edited, by item id; any other item's brief is its text.
  const briefs = new Map<unknown, string>();
  return {
    raw_prompt: (a) => {
      const item = s.items.find((i) => i.id === a.itemId);
      return rawPromptAnswer(item, s.projects.find((p) => p.id === item?.project_id));
    },
    queue_brief: (a) => briefs.get(a.id) ?? s.items.find((i) => i.id === a.id)?.text ?? "",
    // Kept, and the item marked changed so its brief is read again; it stays in its state, as no triager runs here.
    edit_queue_brief: (a) => {
      briefs.set(a.id, a.brief as string);
      s.items = s.items.map((i) => (i.id === a.id ? { ...i, updated_at: new Date().toISOString() } : i));
    },
    set_automerge: (a) => void (s.items = s.items.map((i) => (i.id === a.id ? { ...i, automerge: a.on as boolean } : i))),
    // The item is marked changed, so its page reads its text again.
    set_worker_location: (a) => {
      const change = (i: QueueItem) => ({ ...i, text: withWorkerLocation(i.text, a.location as WorkerLocation), updated_at: new Date().toISOString() });
      s.items = s.items.map((i) => (i.id === a.id ? change(i) : i));
    },
    queue_history: () => [],
    nest_item: (a) => setLead(s, a.id, a.lead as number),
    unnest_item: (a) => setLead(s, a.id, null),
    list_archived_queue: (a) => (s.items.length > 0 ? archivedItems(a as { deleted?: boolean; search?: string | null }) : []),
  };
}

function answers(s: Scenario): Record<string, Answer> {
  const nothing = () => null;
  const none = () => [];
  const switchAt = new Map<string, number>();
  // Images added to messages, by file name, as object URLs of their bytes.
  const attachments = new Map<string, string>();
  const backups = backupAnswers(s.name === "busy-queue");
  return {
    list_projects: () => s.projects,
    list_remote_sessions: () => s.sessions,
    tmux_sessions: () => s.tmux,
    reorder_projects: (a) => reorderProjects(s, a),
    stop_server: (a) => void (s.projects = s.projects.map((p) => ({ ...p, servers: p.servers.filter((v) => v.id !== a.id) }))),
    swept_pull_requests: (a) => entryOr(s.prs, a.cwd, []),
    // `?prsError` makes the harness folder's list fail, as when GitHub is down.
    pull_requests: (a) => {
      if (a.cwd === HARNESS && new URLSearchParams(location.search).has("prsError")) throw "HTTP 503: GitHub is unavailable.";
      return entryOr(s.prs, a.cwd, []);
    },
    git_repo: (a) => ({ worktrees: entryOr(s.trees, a.cwd, [{ path: a.cwd as string, branch: "main" }]), branches: [{ name: "main" }] }),
    origin_url: nothing,
    markdown_files: none,
    commented_pull_requests: none,
    save_seen: nothing,
    save_collapsed_groups: nothing,
    save_expanded_work_row: nothing,
    pr_verdicts: none,
    get_settings: () => settings,
    set_theme: (a) => void (settings.theme = a.theme as string),
    get_project_state: () => ({}),
    get_seen: nothing,
    // new-project's other projects were set up before, so only Recipe app gets a new project's groups.
    get_collapsed_groups: () => (s.name === "new-project" ? ["/", ...s.projects.filter((p) => p.id !== NEW_PROJECT_ID).map((p) => `${p.id}/`)] : null),
    get_expanded_work_rows: none,
    get_pr_pins: () => ({ open_unpinned: [], closed_unpinned: [] }),
    setup_check: () => ({ items: [], restart: false, backup: backups.backup_status().enabled }),
    update_status: () => ({ version: "0.0.0-mock", status: { state: "up_to_date" } }),
    release_history: () => RELEASE_HISTORY,
    health: () => (s.name === "busy-queue" ? [MEMORY_WARNING] : []),
    tickets_closed_today: () => s.closedPerHour,
    global_metrics: (a) => globalMetrics(s, a.project),
    secret_requests: none,
    // The account kind of the project whose item runs in the pane, as the mock has no accounts per session.
    agent_account_kind: (a) => s.projects.find((p) => p.id === s.items.find((i) => i.worker_pane === a.pane)?.project_id)?.account_kind ?? "claude",
    // Saves the picked model on the item whose agent runs in the pane, as terminals.rs `set_agent_model` does.
    set_agent_model: (a) => void (s.items = s.items.map((i) => (i.worker_pane === a.pane ? { ...i, model: a.model as string } : i))),
    list_claude_accounts: () => s.accounts,
    list_paused_claude_accounts: none,
    list_claude_account_thresholds: () => thresholds(s, switchAt),
    set_claude_account_threshold: (a) => void switchAt.set(a.name as string, Math.min(100, Math.max(1, a.percent as number))),
    pending_plugins: none,
    transcript_log: (a) => logPage(entryOr(s.logs, a.transcript, []), a.before, a.after),
    session_artifacts: none,
    pane_dialog: nothing,
    pane_prompting: () => false,
    open_terminal: (a) => streamTerminal(a.onOutput as Channel<ArrayBuffer>),
    write_terminal: nothing,
    resize_terminal: nothing,
    close_terminal: nothing,
    // No microphone here: a session starts and never hears anything.
    dictation_start: nothing,
    dictation_finish: nothing,
    get_plugins: () => settings.plugins,
    pull_request_file_diff: () => ({ file: makeCappedFile() }),
    pull_request_text: () => README_TEXT,
    pending_merge: nothing,
    save_attachment: (a) => {
      const name = `mock-${attachments.size + 1}.png`;
      attachments.set(name, URL.createObjectURL(new Blob([a as unknown as Uint8Array<ArrayBuffer>])));
      return `${ATTACHMENTS}/${name}`;
    },
    read_attachment: (a) => {
      const url = attachments.get(a.name as string);
      if (!url) throw `No image ${a.name}.`;
      return url;
    },
    repo_suggestions: () => REPO_SUGGESTIONS,
    rank_repos: (a) => (a.repos as string[]).filter((r) => r.includes(a.query as string)),
    folder_options: () => ({
      location: settings.folders_location,
      folders: FOLDERS.map((name) => ({ name, path: `${settings.folders_location}/${name}` })),
    }),
    pick_folder: () => PICKED_FOLDER,
    clone_repo: (a) => `${settings.folders_location}/${(a.repo as string).split("/").pop()}`,
    add_project_context: (a) => addProjectContext(s, a),
    ...newProjectAnswers(() => settings.folders_location),
    ...queueAnswers(s),
    ...itemAnswers(s),
    ...qualityAnswers(),
    ...fileAnswers(),
    ...backups,
    ...inboxAnswersWith(MESSAGING_ON),
    ...attachmentStateAnswers(ATTACHMENT_STATE),
    ...googleAnswers((id, path) => addProjectContext(s, { id, path })),
    ...slackAnswers(s.name === "busy-queue"),
    ...commentAnswers(s.name === "busy-queue"),
    ...issueAnswers(s.name === "busy-queue", HARNESS),
    ...jiraAnswers(s.name === "busy-queue"),
    ...timerAnswers(s.name === "busy-queue"),
    ...githubRunAnswers(s.name === "busy-queue"),
    ...backgroundCommandAnswers(s.name === "busy-queue"),
    ...accountUsageAnswers(s.name === "busy-queue", NOW),
    ...githubAppAnswers(() => s.projects),
    ...mainTokenAnswers(),
    ...systemAnswers(() => s.items, (items) => (s.items = items)),
    ...rulesUpdateAnswers(new URLSearchParams(location.search).has("rulesUpdate"), (rules) => (settings.rules = rules)),
    ...sharedAnswers(s.shared),
    ...followAnswers(s),
    ...promptSizeAnswers(() => s.items, () => s.projects),
    ...pullRequestPageAnswers(s),
  };
}

// The entry of `record` named `key`, else `otherwise`: each folder's and session's lists are arrays, never empty values.
function entryOr<T>(record: Record<string, T>, key: unknown, otherwise: T): T {
  return Object.hasOwn(record, key as string) ? record[key as string] : otherwise;
}

// Nests item `id` under `lead`, or under nothing when null.
function setLead(s: Scenario, id: unknown, lead: number | null) {
  s.items = s.items.map((i) => (i.id === id ? { ...i, lead_id: lead } : i));
}

// The handler for mockIPC: the scenario's answer to `cmd`, or a rejection when the scenario is offline.
export function mockBackEnd(s: Scenario, warn: (message: string) => void = console.warn) {
  const table = answers(s);
  // The UI sends every command's arguments as an object, but save_attachment's, which are the image's bytes.
  return async (cmd: string, args: InvokeArgs = {}) => {
    if (s.offline) throw OFFLINE_ERROR;
    if (Object.hasOwn(table, cmd)) return table[cmd](args as Args);
    warn(`mock back end: no answer for ${cmd}`);
    return null;
  };
}
