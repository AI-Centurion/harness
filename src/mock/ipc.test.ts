import { afterEach, expect, test, vi } from "vitest";
import { mockBackEnd, OFFLINE_ERROR, TERMINAL_OUTPUT, TERMINAL_TICK_MS } from "./ipc";
import { scenarioFrom } from "./scenarios";

const busy = scenarioFrom("?scenario=busy-queue");
const HARNESS = busy.projects[0].project_contexts[0].path;
const send = mockBackEnd(busy);

afterEach(() => vi.useRealTimers());

test("answers the lists from the scenario", async () => {
  expect(await send("list_projects")).toBe(busy.projects);
  expect(await send("list_remote_sessions")).toBe(busy.sessions);
  expect(await send("tmux_sessions")).toBe(busy.tmux);
  expect(await send("list_all_queue")).toBe(busy.items);
});

test("answers one project's queue and how many items are working", async () => {
  const site = (await send("list_queue", { project: "site" })) as { project_id: string }[];
  expect(site.length).toBeGreaterThan(0);
  expect(site.every((i) => i.project_id === "site")).toBe(true);
  const working = busy.items.filter((i) => i.state === "working").length;
  expect(await send("queue_working_limit")).toEqual([working, 4]);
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

test("answers the settings and the app's state", async () => {
  expect(await send("get_settings")).toMatchObject({ model: "opus", agent_mode: "terminal" });
  expect(await send("update_status")).toEqual({ version: "0.0.0-mock", status: { state: "up_to_date" } });
  expect(await send("setup_check")).toEqual({ items: [], restart: false });
  expect(await send("get_project_state")).toEqual({});
  expect(await send("get_pr_pins")).toEqual({});
  expect(await send("queue_paused")).toBe(false);
  expect(await send("pane_prompting")).toBe(false);
  for (const cmd of ["markdown_files", "commented_pull_requests", "pr_verdicts", "health", "account_usage", "secret_requests"])
    expect(await send(cmd)).toEqual([]);
  for (const cmd of ["list_claude_accounts", "list_paused_claude_accounts", "pending_plugins", "transcript_log", "session_artifacts"])
    expect(await send(cmd)).toEqual([]);
  for (const cmd of ["queue_ahead", "origin_url", "save_seen", "save_collapsed_groups", "get_seen", "get_collapsed_groups", "assistant_state", "pane_dialog"])
    expect(await send(cmd)).toBeNull();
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
  for (const cmd of ["write_terminal", "resize_terminal", "close_terminal"]) expect(await send(cmd)).toBeNull();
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
