// The sidebar's red count per project, and what a click on a project opens, as App shows them with Tauri's back end
// replaced by fixed lists.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";
import { Markdown } from "./markdown";
import { prCache, setWorktrees } from "./util";

const project = (id: string, name: string, over: Record<string, unknown> = {}) => ({
  id,
  name,
  archived: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [{ path: `/${id}`, tmux_session: null }],
  files: [],
  cloud_sessions: [],
  account: null,
  automatic: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  usage: null,
  queue: 0,
  ...over,
});

const session = (bridge: string, over: Record<string, unknown> = {}) => ({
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

const item = (id: number, project_id: string, over: Record<string, unknown> = {}) => ({
  id,
  project_id,
  state: "working",
  text: `item ${id}`,
  images: [],
  clarify: [],
  name: null,
  description: null,
  persona: null,
  model: null,
  model_reason: null,
  size: null,
  overlaps: [],
  note: null,
  error: null,
  updated_at: "",
  step: null,
  agent_working: true,
  agent_asking: false,
  agent_blocked: null,
  agent_asked: null,
  agent_tokens: null,
  agent_context_window: null,
  worker_pane: null,
  worker_session_id: null,
  parent_id: null,
  spawn_kind: null,
  branch: null,
  ...over,
});

const pr = (number: number, over: Record<string, unknown> = {}) => ({
  number,
  title: `PR ${number}`,
  headRefName: `branch-${number}`,
  url: `https://github.com/o/r/pull/${number}`,
  checks: { state: "passed" as const, failing: [] },
  readyToMerge: true,
  involved: true,
  ...over,
});

type Backend = {
  projects: ReturnType<typeof project>[];
  sessions?: ReturnType<typeof session>[];
  queue?: ReturnType<typeof item>[];
  // Each folder's pull requests and working trees as the sweep finds them.
  swept?: Record<string, ReturnType<typeof pr>[]>;
  trees?: Record<string, { path: string; branch: string | null }[]>;
  seen?: Record<string, number>;
  // The GitHub repository ("owner/name") each folder is a checkout of.
  origins?: Record<string, string>;
  // Whether a project's queue lists its items from `queue`; otherwise it is empty.
  listed?: boolean;
  // The conversation open_clarify returns.
  clarifyTalk?: ReturnType<typeof item>;
};

// Commands not listed here fail, as a call the Mac cannot answer.
const serve = (b: Backend) =>
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    const cwd = (args as { cwd?: string } | undefined)?.cwd ?? "";
    switch (cmd) {
      case "list_projects":
        return b.projects;
      case "list_remote_sessions":
        return b.sessions ?? [];
      case "tmux_sessions":
        return [];
      case "list_queue":
        return b.listed ? (b.queue ?? []).filter((i) => i.project_id === (args as { project: string }).project) : [];
      case "queue_brief":
        return "";
      case "queue_history":
        return [];
      case "open_clarify":
        if (!b.clarifyTalk) throw new Error("not mocked: open_clarify");
        return b.clarifyTalk;
      case "list_all_queue":
        return b.queue ?? [];
      case "queue_ahead":
        return null;
      case "queue_paused":
        return false;
      case "queue_working_limit":
        return [4, 4];
      case "get_seen":
        return b.seen ?? {};
      case "swept_pull_requests":
        if (!b.swept?.[cwd]) throw new Error("not a repository");
        return b.swept[cwd];
      case "git_repo":
        return { worktrees: b.trees?.[cwd] ?? [], branches: [] };
      case "checkout_folder": {
        const { paths, repo } = args as { paths: string[]; repo: string };
        return paths.find((p) => b.origins?.[p] === repo) ?? null;
      }
      case "open_url":
        return null;
      default:
        throw new Error(`not mocked: ${cmd}`);
    }
  });

// The project open when the app starts; the queue loads only while one is.
const select = (project: string | null, view: unknown = null) => localStorage.setItem("selection", JSON.stringify({ project, view }));
const stored = () => JSON.parse(localStorage.getItem("selection") ?? "null");

beforeEach(() => {
  localStorage.clear();
  prCache.clear();
});
afterEach(() => {
  vi.unstubAllGlobals();
  prCache.clear();
});

// The project's name button in the sidebar; the open project's name shows in other places too.
const rowOf = (name: string) => screen.getAllByText(name).find((e) => e.matches("button.name"))!;
// The project's red count, as its label reads; null while it has none.
const countOf = (name: string) => {
  const badge = rowOf(name).querySelector(".waiting");
  return badge ? { label: badge.getAttribute("aria-label"), text: badge.textContent, blocked: badge.classList.contains("blocked") } : null;
};
const settle = async (name: string, check: () => void) => {
  await screen.findAllByText(name);
  await waitFor(check);
};

test("a project with nothing waiting shows no count", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "list_all_queue")).toBe(true));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "git_repo")).toBe(true));
  expect(countOf("Alpha")).toBeNull();
});

test("a linked session asking the user counts once as a question; one that only works does not", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1", "b2"] })],
    sessions: [session("b1", { asking: true }), session("b2", { working: true })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false }));
});

test("a session of a project it is not linked to does not count", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: [] }), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  expect(countOf("Alpha")).toBeNull();
});

test("a queue worker asking the user counts as a question for its own project only", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true }), item(8, "p1", { agent_asking: false })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false }));
  expect(countOf("Beta")).toBeNull();
});

test("a worker whose session is also a linked row counts once, as the worker", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, sessionId: "shared" })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: "shared" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("1 thing waiting for you: 1 question"));
});

test("a worker with no session id does not hide a linked row whose session id is also missing", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, sessionId: null })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: null })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("2 things waiting for you: 2 questions"));
});

test("an item with questions for the user counts, unless its questions conversation already asks", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [
      item(3, "p1", { state: "clarify", agent_working: false }),
      item(4, "p1", { state: "clarify", agent_working: false }),
      item(5, "p2", { state: "clarify", agent_working: false }),
      item(9, "p1", { state: "talking", agent_asking: true, parent_id: 4, spawn_kind: "clarify" }),
    ],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("2 things waiting for you: 2 questions"));
  expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 question");
});

test("an item with questions still counts while its questions conversation starts", async () => {
  serve({
    projects: [project("p1", "Alpha")],
    queue: [item(3, "p1", { state: "clarify", agent_working: false }), item(9, "p1", { state: "talking", agent_asking: false, parent_id: 3, spawn_kind: "clarify" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("1 thing waiting for you: 1 question"));
});

test("an asking conversation about another item, or not about questions, leaves the item counted", async () => {
  serve({
    projects: [project("p1", "Alpha")],
    queue: [
      item(3, "p1", { state: "clarify", agent_working: false }),
      item(9, "p1", { state: "talking", agent_asking: true, parent_id: 3, spawn_kind: "chat" }),
      item(10, "p1", { state: "talking", agent_asking: true, parent_id: 99, spawn_kind: "clarify" }),
    ],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("3 things waiting for you: 3 questions"));
});

test("a pull request counts when it is ready to merge and concerns the user", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: {
      "/p2": [pr(1), pr(2, { readyToMerge: false }), pr(3, { involved: false }), pr(4, { involved: undefined })],
    },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("2 things waiting for you: 2 pull requests ready to merge"));
});

test("Dependabot's pull requests count where the project or folder shows them", async () => {
  serve({
    projects: [
      project("p1", "Alpha"),
      project("p2", "Beta", { dependabot_prs: true }),
      project("p3", "Gamma", { dependabot_prs: true, dependabot_overrides: { "/p3": false } }),
      project("p4", "Delta", { dependabot_prs: false, dependabot_overrides: { "/p4": true } }),
    ],
    swept: {
      "/p2": [pr(1, { involved: false, dependabot: true }), pr(2, { involved: false, dependabot: false })],
      "/p3": [pr(1, { involved: false, dependabot: true })],
      "/p4": [pr(1, { involved: false, dependabot: true })],
    },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
  await waitFor(() => expect(countOf("Delta")?.text).toBe("1"));
  expect(countOf("Gamma")).toBeNull();
});

test("a pull request on a branch with a working tree in the folder counts", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: { "/p2": [pr(1, { involved: false, headRefName: "mine" }), pr(2, { involved: false, headRefName: "theirs" })] },
    trees: { "/p2": [{ path: "/wt", branch: "mine" }] },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
});

test("the working trees the project page found win over the sweep's", async () => {
  setWorktrees("/p2", [{ path: "/wt", branch: "theirs" }]);
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: { "/p2": [pr(1, { involved: false, headRefName: "mine" }), pr(2, { involved: false, headRefName: "theirs" })] },
    trees: { "/p2": [{ path: "/wt", branch: "mine" }] },
  });
  select("p1");
  render(<App />);
  try {
    await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "git_repo").length).toBeGreaterThan(1));
    expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge");
  } finally {
    setWorktrees("/p2", undefined as never);
  }
});

test("the open project counts its page's pull requests; another project counts the sweep's", async () => {
  prCache.set("/p1", [pr(1), pr(2)]);
  prCache.set("/p2", [pr(1), pr(2), pr(3)]);
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma")],
    swept: { "/p1": [pr(1)], "/p2": [pr(1)] },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  expect(countOf("Alpha")?.text).toBe("2");
});

test("a project the sweep has not reached counts the page's last pull requests", async () => {
  prCache.set("/p2", [pr(1), pr(2), pr(3)]);
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")] });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("3"));
});

test("questions and pull requests add up in one count", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, cwd: "/p1" })],
    swept: { "/p1": [pr(1), pr(2)] },
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")).toEqual({ label: "3 things waiting for you: 1 question, 2 pull requests ready to merge", text: "3", blocked: false }));
});

test("the folders of a project's sessions are swept for its pull requests once each", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1", "b2"] })],
    sessions: [session("b1", { cwd: "/elsewhere" }), session("b2", { cwd: "/elsewhere" })],
    swept: { "/elsewhere": [pr(1)] },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
});

test("a blocked session makes the count pulse", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, blocked: "a permission prompt" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () =>
    expect(countOf("Alpha")).toEqual({
      label: "1 thing waiting for you: 1 question; an agent has stopped until you act",
      text: "1",
      blocked: true,
    }),
  );
});

test("a blocked worker of the project makes its count pulse; one of another project does not", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true, agent_blocked: "a usage limit" }), item(8, "p2", { agent_asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.blocked).toBe(true));
  expect(countOf("Beta")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false });
});

test("a blocked worker of another project does not make this project's count pulse", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true }), item(8, "p2", { agent_blocked: "a usage limit" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.text).toBe("1"));
  expect(countOf("Alpha")?.blocked).toBe(false);
});

test("a blocked session that the worker row already counts still makes the count pulse only through the worker", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, blocked: "a prompt", sessionId: "shared" })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: "shared" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.text).toBe("1"));
  expect(countOf("Alpha")?.blocked).toBe(false);
});

// What a click on another project opens.
const click = (name: string) => fireEvent.click(rowOf(name));
const restored = (id: string) => vi.mocked(invoke).mock.calls.some(([c, a]) => c === "get_project_state" && (a as { id: string }).id === id);

test("a click on a project with one question opens the session that asks", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" } }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one pull request ready opens that pull request", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(5)] } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 5, cwd: "/p2" } }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one item with questions opens its brief", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(5, "p2", { state: "clarify", agent_working: false })], seen: { "q\n5": 1 } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null }));
  expect(restored("p2")).toBe(false);
});

test("a selected item with questions and no conversation starts one", async () => {
  const talk = item(9, "p2", { state: "talking", parent_id: 5, spawn_kind: "clarify" });
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(5, "p2", { state: "clarify", agent_working: false })], listed: true, clarifyTalk: talk, seen: { "q\n5": 1 } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_clarify", { id: 5 }));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_clarify")).toHaveLength(1);
});

test("a selected item with questions shows its conversation, not its brief", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(5, "p2", { state: "clarify", agent_working: false }), item(9, "p2", { state: "talking", parent_id: 5, spawn_kind: "clarify", worker_session_id: "s9", worker_pane: "%9" })],
    listed: true,
    seen: { "q\n5": 1 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(document.querySelector(".pane")).not.toBeNull());
  expect(screen.queryByRole("heading", { name: "Questions for you" })).toBeNull();
  expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "open_clarify")).toBe(false);
});

test("a click on a project with two things waiting restores its last view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(5), pr(6)] } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("2"));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
  expect(stored()).toEqual({ project: "p2", view: null });
});

test("a click on a project with nothing waiting restores its last view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")] });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
});

// Blue: something that changed since the user last saw it. A session not working has rank 1; seen at 0, it is blue.
test("a click on a project with one changed session and nothing red opens that session", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" } }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one changed queue worker and nothing red opens its brief", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(12, "p2", { agent_working: false, worker_pane: "%3", state: "working" })],
    seen: { "w\n12": 0, "q\n12": 99 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "list_all_queue")).toBe(true));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(stored()?.project).toBe("p2"));
  expect(stored()).toEqual({ project: "p2", view: null });
  expect(restored("p2")).toBe(false);
});

test("a click on a project with something red and something blue restores its last view", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    swept: { "/p2": [pr(5)] },
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
});

test("a click on a project with two changed sessions restores its last view", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1", "b2"] })],
    sessions: [session("b1"), session("b2")],
    seen: { "s\nb1": 0, "s\nb2": 0 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
});

test("a Markdown link to a pull request of a repository with a folder here opens the pull request view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], origins: { "/p2": "o/r" } });
  select("p1");
  render(
    <>
      <App />
      <Markdown text="[the pull request](https://github.com/o/r/pull/7)" />
    </>,
  );
  await screen.findAllByText("Alpha");
  fireEvent.click(screen.getByText("the pull request"));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 7, cwd: "/p2" } }));
  expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "open_url")).toBe(false);
});

test("a Markdown link to a pull request of a repository with no folder here opens in the browser", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  select("p1");
  render(
    <>
      <App />
      <Markdown text="[the pull request](https://github.com/o/r/pull/7)" />
    </>,
  );
  await screen.findAllByText("Alpha");
  fireEvent.click(screen.getByText("the pull request"));
  await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://github.com/o/r/pull/7" }));
});
