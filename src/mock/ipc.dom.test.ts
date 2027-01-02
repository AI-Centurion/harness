import { afterEach, expect, test, vi } from "vitest";
import { ATTACHMENTS, mockBackEnd, OFFLINE_ERROR, PICKED_FOLDER, REPO_SUGGESTIONS, TERMINAL_OUTPUT, TERMINAL_TICK_MS } from "./ipc";
import { scenarioFrom } from "./scenarios";
import { RELEASE_HISTORY } from "./releases";
import { globalMetrics } from "./globalMetrics";
import { archivedItems } from "./archive";
import { makeItem, makeProject } from "./fixtures";
import { ITEM_WITH_RUNS } from "./githubRuns";
import type { LogPage } from "../logPage";
import type { AccountKind } from "../util/types";
import { README_TEXT } from "./markdownDocument";
import type { QueueItem } from "../util/queueTypes";

const busy = scenarioFrom("?scenario=busy-queue");
const HARNESS = busy.projects[0].project_contexts[0].path;
const send = mockBackEnd(busy);

afterEach(() => vi.useRealTimers());

test("answers the lists from the scenario", async () => {
  expect(await send("list_projects")).toBe(busy.projects);
  expect(await send("list_remote_sessions")).toBe(busy.sessions);
  expect(await send("tmux_sessions")).toBe(busy.tmux);
  expect(await send("list_all_queue")).toBe(busy.items);
  expect(await send("list_claude_accounts")).toBe(busy.accounts);
  expect(busy.accounts.map((a) => a.kind)).toEqual(["claude", "deepseek"]);
  expect(await mockBackEnd(scenarioFrom("?scenario=empty"))("list_claude_accounts")).toEqual([]);
  expect(await send("list_claude_account_thresholds")).toEqual({ "@main": 95, work: 95 });
  expect(await mockBackEnd(scenarioFrom("?scenario=empty"))("list_claude_account_thresholds")).toEqual({ "@main": 95 });
});

test("answers the account kind of the project a pane's item is on, Claude for a pane no item holds", async () => {
  expect(await send("agent_account_kind", { pane: "%7" })).toBe("deepseek");
  expect(await send("agent_account_kind", { pane: "%999" })).toBe("claude");
});

test("keeps a switch threshold it is given, within 1 to 100", async () => {
  const back = mockBackEnd(scenarioFrom("?scenario=busy-queue"));
  await back("set_claude_account_threshold", { name: "work", percent: 80 });
  await back("set_claude_account_threshold", { name: "@main", percent: 140 });
  expect(await back("list_claude_account_thresholds")).toEqual({ "@main": 100, work: 80 });
  await back("set_claude_account_threshold", { name: "work", percent: 0 });
  expect(await back("list_claude_account_thresholds")).toEqual({ "@main": 100, work: 1 });
});

test("the main login has a token once one is saved", async () => {
  const back = mockBackEnd(scenarioFrom("?scenario=busy-queue"));
  expect(await back("main_claude_token_saved")).toBe(false);
  await back("save_main_claude_token", { token: "tok" });
  expect(await back("main_claude_token_saved")).toBe(true);
});

test("answers one project's queue and how many items are working", async () => {
  const site = (await send("list_queue", { project: "site" })) as { project_id: string }[];
  expect(site.length).toBeGreaterThan(0);
  expect(site.every((i) => i.project_id === "site")).toBe(true);
  const working = busy.items.filter((i) => i.state === "working").length;
  expect(await send("queue_working_limit")).toEqual([working, 4]);
});

test("fills every limit for a project with an item that could start, and none for one without", async () => {
  expect(await send("queue_full_limits", { project: "harness" })).toEqual({ agents: [4, 4], wip: [1, 1], trees: [4, 4] });
  // site's only item is working; empty has none.
  expect(await send("queue_full_limits", { project: "site" })).toEqual({ agents: null, wip: null, trees: null });
  expect(await mockBackEnd(scenarioFrom("?scenario=empty"))("queue_full_limits", { project: "harness" })).toEqual({ agents: null, wip: null, trees: null });
  // A paused project, or one below the agent work line, starts nothing, so none of its limits is full.
  const before = busy.projects;
  await send("set_queue_paused", { project: "harness", on: true });
  expect(await send("queue_full_limits", { project: "harness" })).toEqual({ agents: null, wip: null, trees: null });
  await send("set_queue_paused", { project: "harness", on: false });
  await send("reorder_projects", { ids: ["site", "harness", "api"], below: ["harness"] });
  expect(await send("queue_full_limits", { project: "harness" })).toEqual({ agents: null, wip: null, trees: null });
  busy.projects = before;
});

test("pauses a project's queue, and says a project below the agent work line starts nothing unless paused", async () => {
  const before = busy.projects;
  expect(await send("queue_paused", { project: "harness" })).toBe(false);
  expect(await send("queue_paused", { project: "site" })).toBe(true);
  expect(await send("queue_ahead", { project: "harness" })).toBeNull();
  expect(await send("queue_ahead", { project: "api" })).toBe("below_line");
  expect(await send("queue_ahead", { project: "none" })).toBeNull();
  await send("set_queue_paused", { project: "api", on: true });
  expect(await send("queue_paused", { project: "api" })).toBe(true);
  expect(await send("queue_ahead", { project: "api" })).toBeNull();
  expect(before.find((p) => p.id === "api")!.paused).toBe(false);
  busy.projects = before;
});

test("saves the project order and which projects sit below the agent work line, archived ones last", async () => {
  const before = busy.projects;
  await send("reorder_projects", { ids: ["api", "harness", "site"], below: ["site"] });
  const after = (await send("list_projects")) as typeof before;
  expect(after.map((p) => [p.id, p.below_line])).toEqual([["api", false], ["harness", false], ["site", true], ["old", false]]);
  busy.projects = before;
});

test("stopping a server takes it off its project's list", async () => {
  const before = busy.projects;
  await send("stop_server", { id: 1 });
  const after = (await send("list_projects")) as typeof before;
  expect(after.flatMap((p) => p.servers.map((v) => v.name))).toEqual(["docs", "checkout-page"]);
  busy.projects = before;
});

test("answers a folder's pull requests and working trees, and none for a folder without", async () => {
  expect(await send("pull_requests", { cwd: HARNESS })).toBe(busy.prs[HARNESS]);
  expect(await send("swept_pull_requests", { cwd: HARNESS })).toBe(busy.prs[HARNESS]);
  expect(await send("pull_requests", { cwd: "/none" })).toEqual([]);
  expect(await send("swept_pull_requests", { cwd: "/none" })).toEqual([]);
  expect(await send("git_repo", { cwd: HARNESS })).toEqual({ worktrees: busy.trees[HARNESS], branches: [{ name: "main" }] });
  expect(await send("git_repo", { cwd: "/none" })).toEqual({ worktrees: [{ path: "/none", branch: "main" }], branches: [{ name: "main" }] });
  expect(await send("folder_repos", { paths: ["/a", "/b"] })).toEqual([null, null]);
});

test("only busy-queue is short of memory", async () => {
  expect(await send("health")).toMatchObject([{ title: "The Mac is short of memory", memory_users: expect.arrayContaining([{ name: "Slack", bytes: expect.any(Number) }]) }]);
  for (const name of ["empty", "guest"]) expect(await mockBackEnd(scenarioFrom(`?scenario=${name}`))("health")).toEqual([]);
});

test("answers the settings and the app's state", async () => {
  expect(await send("get_settings")).toMatchObject({ folders_location: "/Users/me/workspace" });
  expect(await send("update_status")).toEqual({ version: "0.0.0-mock", status: { state: "up_to_date" } });
  expect(await send("setup_check")).toEqual({ items: [], restart: false, backup: true });
  expect(await send("get_project_state")).toEqual({});
  expect(await send("get_pr_pins")).toEqual({ open_unpinned: [], closed_unpinned: [] });
  expect(await send("pane_prompting")).toBe(false);
  for (const cmd of ["markdown_files", "commented_pull_requests", "pr_verdicts", "secret_requests"])
    expect(await send(cmd)).toEqual([]);
  for (const cmd of ["get_expanded_work_rows", "list_paused_claude_accounts", "pending_plugins", "session_artifacts"])
    expect(await send(cmd)).toEqual([]);
  for (const cmd of ["origin_url", "save_seen", "save_collapsed_groups", "save_expanded_work_row", "get_seen", "get_collapsed_groups", "pane_dialog"])
    expect(await send(cmd)).toBeNull();
});

test("answers a worker's log from the scenario a page at a time, and none for a session without one", async () => {
  const log = busy.logs["sid-dark-mode-toggle"];
  const at = (args: object) => send("transcript_log", { sessionId: "sid-dark-mode-toggle", transcript: "sid-dark-mode-toggle", ...args });
  expect(log.map((e) => e.kind)).toContain("compacted");
  // Opened: its last 30 messages, starting at the oldest of them; then the page before reaches its start.
  const opened = (await at({})) as LogPage;
  expect(opened.entries.filter((e) => e.kind !== "tool" && e.kind !== "compacted")).toHaveLength(30);
  expect(opened).toMatchObject({ start: log.indexOf(opened.entries[0]), end: log.length, running: null, unknown: [] });
  expect(await at({ before: opened.start })).toEqual({ entries: log.slice(0, opened.start), start: 0, end: opened.start });
  // A refresh gives what came after; one past the end opens the log again.
  expect(await at({ after: log.length - 1 })).toEqual({ entries: log.slice(-1), start: log.length - 1, end: log.length, running: null, unknown: [] });
  expect(await at({ after: log.length + 5 })).toEqual(opened);
  expect(await send("transcript_log", { sessionId: "none", transcript: "none" })).toEqual({ entries: [], start: 0, end: 0, running: null, unknown: [] });
});

test("answers an item's brief and history, and the archive", async () => {
  const first = busy.items[0];
  expect(await send("queue_brief", { id: first.id })).toBe(first.text);
  expect(await send("queue_brief", { id: -1 })).toBe("");
  expect(await send("queue_history", { id: first.id })).toEqual([]);
  const archivedIds = async (args: object) => ((await send("list_archived_queue", { project: "harness", ...args })) as QueueItem[]).map((i) => i.id);
  expect(await archivedIds({})).toEqual([98, 97, 94, 95, 93, 90]);
  expect(await archivedIds({ deleted: true })).toContain(91);
  expect(await archivedIds({ search: "JIRA" })).toEqual([94]);
});

test("turns an item's automerge on and off", async () => {
  const [first] = busy.items;
  const automerge = async () => ((await send("list_all_queue")) as QueueItem[]).find((i) => i.id === first.id)!.automerge;
  await send("set_automerge", { id: first.id, on: true });
  expect(await automerge()).toBe(true);
  await send("set_automerge", { id: first.id, on: false });
  expect(await automerge()).toBe(false);
});

test("writes an item's worker location into its text", async () => {
  const scenario = { ...busy };
  const [first] = scenario.items;
  const back = mockBackEnd(scenario);
  await back("set_worker_location", { id: first.id, location: "GitHub" });
  const items = (await back("list_all_queue")) as QueueItem[];
  expect(items.find((i) => i.id === first.id)!.text).toBe(`${first.text}\n\nWorker location: GitHub`);
});

test("keeps an edited brief and marks its item changed, so the brief is read again", async () => {
  const [first, second] = busy.items;
  const before = first.updated_at;
  expect(await send("edit_queue_brief", { id: first.id, brief: "## Approach\nMine" })).toBeUndefined();
  expect(await send("queue_brief", { id: first.id })).toBe("## Approach\nMine");
  expect(await send("queue_brief", { id: second.id })).toBe(second.text);
  const items = (await send("list_all_queue")) as QueueItem[];
  expect(items.find((i) => i.id === first.id)!.updated_at).not.toBe(before);
  expect(items.find((i) => i.id === second.id)!.updated_at).toBe(second.updated_at);
});

test("answers the project settings and the plugins", async () => {
  expect(await send("get_project_settings", { id: "harness" })).toEqual({ instructions: "", github_runner_account: "", app_github_runner_account: "@auto" });
  expect(await send("get_plugins")).toMatchObject({ org: ["security-review@acme"] });
});

test("answers a scenario pull request's page, and GitHub's error for one that is not there", async () => {
  const pr = busy.prs[HARNESS][0];
  expect(await send("pull_request_diff", { cwd: HARNESS, number: pr.number })).toMatchObject({ number: pr.number, title: pr.title, url: pr.url, state: "OPEN" });
  await expect(send("pull_request_diff", { cwd: HARNESS, number: 999 })).rejects.toBe(`no pull request #999 in ${HARNESS}`);
  await expect(send("pull_request_diff", { cwd: "/none", number: pr.number })).rejects.toBe(`no pull request #${pr.number} in /none`);
  expect(await send("saved_pull_request_diff", { cwd: HARNESS, number: pr.number })).toBeNull();
  expect(await send("pull_request_file_diff", { cwd: HARNESS, number: pr.number, path: "src/generated/schema.ts" })).toMatchObject({ file: { left: 0, add: 125 } });
  expect(await send("pull_request_text", { cwd: HARNESS, reference: "head", path: "stacks/cloudfront/README.md" })).toBe(README_TEXT);
  expect(await send("pending_merge", { cwd: HARNESS, number: pr.number })).toBeNull();
});

test("streams the canned terminal output to the open terminal, one chunk a tick", async () => {
  vi.useFakeTimers();
  const onmessage = vi.fn();
  await send("open_terminal", { onOutput: { onmessage } });
  expect(onmessage).not.toHaveBeenCalled();
  vi.advanceTimersByTime(TERMINAL_TICK_MS);
  expect(onmessage).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(TERMINAL_TICK_MS * TERMINAL_OUTPUT.length);
  const text = onmessage.mock.calls.map(([bytes]) => new TextDecoder().decode(bytes as ArrayBuffer));
  expect(text).toEqual(TERMINAL_OUTPUT);
  for (const cmd of ["write_terminal", "resize_terminal", "close_terminal", "dictation_start", "dictation_finish"]) expect(await send(cmd)).toBeNull();
});

test("warns about a command it has no answer for and returns null", async () => {
  const warn = vi.fn();
  expect(await mockBackEnd(busy, warn)("no_such_command")).toBeNull();
  expect(warn).toHaveBeenCalledWith("mock back end: no answer for no_such_command");
});

test("warns on the console by default", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  await mockBackEnd(busy)("no_such_command");
  expect(warn).toHaveBeenCalledWith("mock back end: no answer for no_such_command");
  warn.mockRestore();
});

test("fails every command when the scenario is offline", async () => {
  const offline = mockBackEnd(scenarioFrom("?scenario=offline"));
  await expect(offline("list_projects")).rejects.toBe(OFFLINE_ERROR);
});

test("keeps an added image and reads it back by its file name, and refuses one it never saved", async () => {
  URL.createObjectURL = vi.fn(() => "blob:1");
  const images = mockBackEnd(scenarioFrom("?scenario=guest"));
  expect(await images("save_attachment", new Uint8Array([1, 2, 3]) as never)).toBe(`${ATTACHMENTS}/mock-1.png`);
  expect(await images("read_attachment", { name: "mock-1.png" })).toBe("blob:1");
  await expect(images("read_attachment", { name: "mock-2.png" })).rejects.toBe("No image mock-2.png.");
});

test("answers the Add project context dialog: suggestions, ranking, folders, the picker and a clone", async () => {
  expect(await send("repo_suggestions")).toBe(REPO_SUGGESTIONS);
  expect(await send("rank_repos", { query: "acme/g", repos: REPO_SUGGESTIONS })).toEqual(["acme/gadgets"]);
  const options = (await send("folder_options")) as { location: string; folders: { name: string; path: string }[] };
  expect(options.location).toBe("/Users/me/workspace");
  expect(options.folders[0]).toEqual({ name: "harness", path: "/Users/me/workspace/harness" });
  expect(await send("pick_folder")).toBe(PICKED_FOLDER);
  expect(await send("clone_repo", { id: "harness", repo: "acme/widgets" })).toBe("/Users/me/workspace/widgets");
});

test("adds a folder to a project's context once, and refuses a project that is not there", async () => {
  const s = scenarioFrom("?scenario=busy-queue");
  const add = mockBackEnd(s);
  expect(await add("add_project_context", { id: "harness", path: "/Users/me/workspace/notes" })).toBe(true);
  expect(await add("add_project_context", { id: "harness", path: "/Users/me/workspace/notes" })).toBe(false);
  expect(s.projects[0].project_contexts.map((c) => c.path)).toEqual([HARNESS, "/Users/me/workspace/notes"]);
  await expect(add("add_project_context", { id: "nope", path: "/x" })).rejects.toBe("no project nope");
});

test("adding a folder saves its Dependabot choice only where it differs from the project's switch", async () => {
  const s = scenarioFrom("?scenario=busy-queue");
  const add = mockBackEnd(s);
  const project = s.projects[0];
  project.dependabot_prs = true;
  project.dependabot_overrides = { "/code/kept": false, [HARNESS]: false };
  expect(await add("add_project_context", { id: "harness", path: "/code/off", dependabot: false })).toBe(true);
  expect(await add("add_project_context", { id: "harness", path: HARNESS, dependabot: true })).toBe(false);
  expect(await add("add_project_context", { id: "harness", path: "/code/unsaid" })).toBe(true);
  expect(project.dependabot_overrides).toEqual({ "/code/kept": false, "/code/off": false });
  project.dependabot_prs = false;
  await add("add_project_context", { id: "harness", path: "/code/on", dependabot: true });
  await add("add_project_context", { id: "harness", path: "/code/off", dependabot: false });
  expect(project.dependabot_overrides).toEqual({ "/code/kept": false, "/code/on": true });
});

test("answers an agent's prompt size with the production rules of a project set to Production", async () => {
  const names = async (project: string) => {
    const itemId = busy.items.find((i) => i.project_id === project)?.id;
    return ((await send("prompt_size", { itemId })) as { sources: { name: string }[] }).sources.map((s) => s.name);
  };
  expect(busy.projects.find((p) => p.id === "harness")?.production).toBe(true);
  expect(await names("harness")).toContain("Production rules");
  expect(await names("api")).not.toContain("Production rules");
});

test("answers an agent's raw prompt with both copies, or why there are none for a DeepSeek account or no session", async () => {
  const itemId = (project: string, session: boolean) => busy.items.find((i) => i.project_id === project && !!i.worker_session_id === session)?.id;
  expect(busy.projects.find((p) => p.account_kind === "deepseek")?.id).toBe("api");
  expect(await send("raw_prompt", { itemId: itemId("harness", true) })).toMatchObject({ kind: "copies" });
  expect(await send("raw_prompt", { itemId: itemId("harness", false) })).toMatchObject({ kind: "noCopies" });
  expect(await send("raw_prompt", { itemId: itemId("api", true) })).toMatchObject({ kind: "noCopies" });
});

test("keeps the theme it is given in the settings it answers, and leaves the other settings alone", async () => {
  const before = { ...((await send("get_settings")) as { theme: string }) };
  await send("set_theme", { theme: "mock-theme" });
  expect(await send("get_settings")).toEqual({ ...before, theme: "mock-theme" });
  await send("set_theme", { theme: before.theme });
});

test("answers the release history, the tickets closed today and the metrics from the scenario", async () => {
  expect(await send("release_history")).toBe(RELEASE_HISTORY);
  expect(await send("tickets_closed_today")).toBe(busy.closedPerHour);
  expect(await send("global_metrics", { project: "harness" })).toEqual(globalMetrics(busy, "harness"));
});

test("nests an item under another and takes it out again", async () => {
  const s = scenarioFrom("?scenario=busy-queue");
  const back = mockBackEnd(s);
  const [lead, item] = s.items;
  await back("nest_item", { id: item.id, lead: lead.id });
  expect(s.items.find((i) => i.id === item.id)?.lead_id).toBe(lead.id);
  expect(s.items.find((i) => i.id === lead.id)?.lead_id).toBe(lead.lead_id);
  await back("unnest_item", { id: item.id });
  expect(s.items.find((i) => i.id === item.id)?.lead_id).toBeNull();
});

test("lists no archived items for a scenario with no items, and adds a reported issue to its items", async () => {
  const s = scenarioFrom("?scenario=empty");
  const back = mockBackEnd(s);
  expect(await back("list_archived_queue", { project: "harness" })).toEqual([]);
  const item = (await back("start_issue_report")) as QueueItem;
  expect(s.items).toEqual([item]);
});

test("gives the busy queue the Slack threads, comment threads, issues, Jira, timers, runs, commands and usage, and an empty one none", async () => {
  const empty = mockBackEnd(scenarioFrom("?scenario=empty"));
  const calls: [string, Record<string, unknown>][] = [
    ["slack_threads", {}],
    ["comment_threads", {}],
    ["folder_repos", { paths: [HARNESS] }],
    ["jira_account", {}],
    ["list_timers", {}],
    ["item_github_runs", { itemId: ITEM_WITH_RUNS }],
    ["background_commands", { transcript: "sid-dark-mode-toggle" }],
    ["account_usage", {}],
  ];
  for (const [cmd, args] of calls) {
    const [busyAnswer, emptyAnswer] = [await send(cmd, args), await empty(cmd, args)];
    expect(busyAnswer, cmd).not.toEqual(emptyAnswer);
    expect(emptyAnswer === null || (Array.isArray(emptyAnswer) && emptyAnswer.every((a) => a === null)) || (Array.isArray(emptyAnswer) && emptyAnswer.length === 0), cmd).toBe(true);
  }
});

test("a project it does not know is not paused, and an item's account kind is its project's, even when empty", async () => {
  const s = scenarioFrom("?scenario=empty");
  s.projects = [makeProject("p", "P", { account_kind: "" as AccountKind })];
  s.items = [makeItem({ id: 1, project_id: "p", worker_pane: "%1" })];
  const back = mockBackEnd(s);
  expect(await back("queue_paused", { project: "nowhere" })).toBe(false);
  expect(await back("agent_account_kind", { pane: "%1" })).toBe("");
});

test("answers the raw prompt of an item it does not know with why there are no copies", async () => {
  expect(await send("raw_prompt", { itemId: 9999 })).toMatchObject({ kind: "noCopies", reason: expect.stringContaining("The proxy saved no copy") });
});

test("lists the archived items once the scenario has one item", async () => {
  const s = scenarioFrom("?scenario=empty");
  s.items = [makeItem({ id: 1 })];
  expect(await mockBackEnd(s)("list_archived_queue", {})).toEqual(archivedItems({}));
  expect(archivedItems({})).not.toEqual([]);
});

test("with ?rulesUpdate, the rules update shows until its rules are restored, which Settings then shows", async () => {
  window.history.replaceState(null, "", "/mock.html?rulesUpdate");
  try {
    const back = mockBackEnd(scenarioFrom("?scenario=busy-queue"));
    expect(await back("rules_last_update")).toMatchObject({ seen: false });
    await back("mark_rules_update_seen");
    expect(await back("rules_last_update")).toMatchObject({ seen: true });
    const restored = await back("restore_rules_before_update");
    expect(await back("get_settings")).toMatchObject({ rules: restored });
    expect(await back("rules_last_update")).toBeNull();
  } finally {
    window.history.replaceState(null, "", "/");
  }
});

test("a Google Drive document is added to the project's context", async () => {
  const back = mockBackEnd(scenarioFrom("?scenario=busy-queue"));
  const [{ id }] = busy.projects;
  await back("add_drive_context", { id, file: "brief" });
  const [project] = (await back("list_projects")) as typeof busy.projects;
  expect(project.project_contexts.map((c) => c.path)).toContain(`/Users/me/harness-harness/projects/${id}/google-drive/Recipe app brief`);
});
