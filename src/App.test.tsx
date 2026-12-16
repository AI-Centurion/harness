// The sidebar's red count per project, and what a click on a project opens, as App shows them with Tauri's back end
// replaced by fixed lists.
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App, { FindBar } from "./App";
import { Markdown } from "./markdown";
import { makeItem, makePr, makeProject, makeSession } from "./mock/fixtures";
import { CHATS, GUEST_ME, OWNER_ME, PEOPLE, makeShared, sharedAnswers, type Shared } from "./mock/shared";
import { followView } from "./chat";
import type { Whoami } from "./sharing";
import { phoneLayout } from "./util";
import { playChime, setChimesOn } from "./app/useChimes";
import { cachePrs, prCache, prCacheAt, setWorktrees, type Project, type QueueItem } from "./util";

const project = makeProject;
const session = makeSession;
const pr = makePr;
// A working item, as most of these tests need, numbered and placed in a project.
const item = (id: number, project_id: string, over: Partial<QueueItem> = {}) =>
  makeItem({ id, project_id, state: "working", text: `item ${id}`, agent_working: true, ...over });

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
  // What get_project_state returns: the view last open in a project, as saved on the back end.
  state?: { view: unknown };
  // What whoami returns: who this window is. Unset, the call fails, and the window stays the owner's.
  me?: unknown;
  // The chats, answering the chat commands (mock/shared.ts). Unset, they fail, and the owner's window shows no chat, as
  // when sharing is off.
  shared?: Shared;
  // What get_settings returns. Unset, the call fails, and the app keeps its defaults.
  settings?: unknown;
  // Answers to other commands, by name.
  more?: Record<string, (args: Record<string, unknown>) => unknown>;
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
      case "queue_full_limits":
        return { agents: null, wip: null, trees: null };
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
      case "whoami":
        if (!b.me) throw new Error("not mocked: whoami");
        return b.me;
      case "get_settings":
        if (!b.settings) throw new Error("not mocked: get_settings");
        return b.settings;
      case "get_project_state":
        if (!b.state) throw new Error("not mocked: get_project_state");
        return b.state;
      default: {
        const answer = b.more?.[cmd] ?? (b.shared && sharedAnswers(b.shared)[cmd]);
        if (!answer) throw new Error(`not mocked: ${cmd}`);
        return answer(args as Record<string, unknown>);
      }
    }
  });

// The project open when the app starts; the queue loads only while one is.
const select = (project: string | null, view: unknown = null) => localStorage.setItem("selection", JSON.stringify({ project, view }));
const stored = () => JSON.parse(localStorage.getItem("selection") ?? "null");

beforeEach(() => {
  localStorage.clear();
  prCache.clear();
  prCacheAt.clear();
});
afterEach(() => {
  vi.unstubAllGlobals();
  prCache.clear();
  prCacheAt.clear();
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

test("the sound switch saved off silences the chime once the app has loaded its settings", async () => {
  const context = vi.fn();
  vi.stubGlobal("AudioContext", context);
  setChimesOn(true);
  serve({ projects: [project("p1", "Alpha")], settings: { relevant_prs_only: true, personas: { personas: [] }, chimes: false } });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_settings")).toBe(true));
  await act(async () => {});
  await playChime(1);
  expect(context).not.toHaveBeenCalled();
  setChimesOn(true);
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

test("a pull request in a folder several projects share counts only where a queue item is on it", async () => {
  const shared = { project_contexts: [{ path: "/shared", tmux_session: null }] };
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", shared), project("p3", "Gamma", shared)],
    swept: { "/shared": [pr(1, { headRefName: "ticket" }), pr(2)] },
    queue: [item(5, "p3", { branch: "ticket" })],
  });
  select("p1");
  render(<App />);
  await settle("Gamma", () => expect(countOf("Gamma")?.text).toBe("2"));
  expect(countOf("Beta")?.text).toBe("1");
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

test("a pull request merged in the open project leaves its count before the next poll or sweep answers", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  let merged = false;
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: { "/p1": [pr(1)], "/p2": [] },
    more: {
      // GitHub's list still has the pull request until the merge; after it, no poll answers.
      pull_requests: () => (merged ? new Promise(() => {}) : [pr(1)]),
      pull_request_diff: () => ({
        ...pr(1),
        headRefOid: "aaa",
        baseRefName: "main",
        state: "OPEN",
        isDraft: false,
        mergeable: "MERGEABLE",
        mergeStateStatus: "CLEAN",
        autoMergeRequest: null,
        autoMergeAllowed: false,
        reviewRequested: false,
        mine: true,
        createdAt: "2026-03-04T12:00:00Z",
        author: null,
        reviewers: null,
        body: "",
        files: [],
        commits: null,
      }),
      saved_pull_request_diff: () => null,
      pending_merge: () => null,
      merge_pull_request: () => {
        merged = true;
        return { reviewer: "", note: "", conflicts: [] };
      },
    },
  });
  select("p1", { session: "project", pr: 1, cwd: "/p1" });
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.text).toBe("1"));
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(screen.getByRole("button", { name: "Squash and merge into main" }));
  await screen.findByText(/This pull request was merged\./);
  click("Beta");
  await waitFor(() => expect(stored()?.project).toBe("p2"));
  expect(countOf("Alpha")).toBeNull();
  // The sweep asked once per folder, at start: no answer of it came after the merge.
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "swept_pull_requests")).toHaveLength(2);
});

test("another project counts the page's list once it is newer than the sweep's", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(1), pr(2)] } });
  select("p1");
  const { rerender } = render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("2"));
  vi.spyOn(Date, "now").mockReturnValue(Date.now() + 1000);
  try {
    // Stored with no sweep answer after it; the next render counts it.
    cachePrs("/p2", [pr(1)]);
    rerender(<App />);
    await waitFor(() => expect(countOf("Beta")?.text).toBe("1"));
  } finally {
    vi.mocked(Date.now).mockRestore();
  }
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
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one pull request ready opens that pull request", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(5)] } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 5, cwd: "/p2" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one item with questions opens its brief", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(5, "p2", { state: "clarify", agent_working: false })], seen: { "q\n5": 1 } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 5 }));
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
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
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
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" }, brief: null }));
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
  expect(stored()).toEqual({ project: "p2", view: null, brief: 12 });
  expect(restored("p2")).toBe(false);
});

// A queue worker that replied and then started working again, before anyone opened it.
test("a worker's blue dot stays when it starts working again, and goes when the worker is opened", async () => {
  const backend: Backend = {
    projects: [project("p1", "Alpha")],
    queue: [item(12, "p1", { agent_working: false, worker_pane: "%3", state: "working" })],
    listed: true,
    seen: { "w\n12": 0, "q\n12": 0 },
    more: { save_seen: () => null, save_collapsed_groups: () => null },
  };
  serve(backend);
  select("p1");
  render(<App />);
  // The group's heading; its dot shows only while the group is shut.
  const agents = () => screen.getByRole("button", { name: /^Agents/ });
  const row = () => document.querySelector(".agent-row")!;
  await waitFor(() => expect(row()?.querySelector(".dot.unread")).toBeTruthy());
  backend.queue = [item(12, "p1", { agent_working: true, worker_pane: "%3", state: "working" })];
  await waitFor(() => expect(row().querySelector(".spinner")).toBeTruthy(), { timeout: 4000 });
  expect(row().querySelector(".dot.unread")).toBeTruthy();
  fireEvent.click(agents());
  await waitFor(() => expect(agents().getAttribute("aria-label")).toBe("Agents, 1 hidden, something here changed"));
  fireEvent.click(agents());
  await waitFor(() => expect(row()).toBeTruthy());
  fireEvent.click(within(row() as HTMLElement).getByText("item 12"));
  await waitFor(() => expect(row().querySelector(".dot.unread")).toBeNull());
  fireEvent.click(agents());
  await waitFor(() => expect(agents().getAttribute("aria-label")).toBe("Agents, 1 hidden"));
  fireEvent.click(agents());
  await waitFor(() => expect(row()).toBeTruthy());
});

test("a click on a project with one thing red and one blue opens the red one", async () => {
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
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 5, cwd: "/p2" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with two things red and one blue restores its last view", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    swept: { "/p2": [pr(5), pr(6)] },
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("2"));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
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
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 7, cwd: "/p2" }, brief: null }));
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

// The selection saved by the last run, as App reads it at start and writes it back at once.
test.each([
  ["nothing saved", null, { project: null, view: null, brief: null }],
  ["unreadable JSON", "{", { project: null, view: null, brief: null }],
  ["a project id that is not text", JSON.stringify({ project: 7, view: null }), { project: null, view: null, brief: null }],
  ["a session view", JSON.stringify({ project: "p1", view: { session: "b1" } }), { project: "p1", view: { session: "b1" }, brief: null }],
  ["a session id that is not text", JSON.stringify({ project: "p1", view: { session: 3 } }), { project: "p1", view: null, brief: null }],
  ["a pull request with its folder", JSON.stringify({ project: "p1", view: { session: "project", pr: 5, cwd: "/p1" } }), { project: "p1", view: { session: "project", pr: 5, cwd: "/p1" }, brief: null }],
  ["a pull request without its folder", JSON.stringify({ project: "p1", view: { session: "project", pr: 5 } }), { project: "p1", view: null, brief: null }],
  ["a file without its folder", JSON.stringify({ project: "p1", view: { session: "project", file: "a.md" } }), { project: "p1", view: null, brief: null }],
  ["a file with a folder that is not text", JSON.stringify({ project: "p1", view: { session: "project", file: "a.md", cwd: 1 } }), { project: "p1", view: null, brief: null }],
  ["an open queue item", JSON.stringify({ project: "p1", view: null, brief: 12 }), { project: "p1", view: null, brief: 12 }],
  ["a queue item id that is not a whole number", JSON.stringify({ project: "p1", view: null, brief: "12" }), { project: "p1", view: null, brief: null }],
])("a saved selection with %s starts as read", async (_, saved, expected) => {
  serve({ projects: [project("p1", "Alpha")] });
  if (saved !== null) localStorage.setItem("selection", saved);
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(stored()).toEqual(expected));
});

test("a project's saved view on the back end opens at start when it is valid", async () => {
  serve({ projects: [project("p1", "Alpha")], state: { view: { session: "b9" } } });
  select("p1");
  render(<App />);
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: { session: "b9" }, brief: null }));
});

test("a project's saved view on the back end without its folder is dropped", async () => {
  serve({ projects: [project("p1", "Alpha")], state: { view: { session: "project", pr: 4 } } });
  select("p1");
  render(<App />);
  await waitFor(() => expect(restored("p1")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: null, brief: null });
});

// After a restart the project and view this window last showed open again, whatever another device saved on the back
// end since (a phone opens the unread item a tapped notification names) and whatever is unread.
test("a saved view opens at start over the back end's view of another device and an unread session", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1", "b9"] })],
    sessions: [session("b1"), session("b9")],
    seen: { "s\nb9": 0 },
    state: { view: { session: "b9" } },
  });
  select("p1", { session: "b1" });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: { session: "b1" }, brief: null });
});

test("a queue item open before a restart opens again at start", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(12, "p1", { state: "queued", agent_working: false, description: "The saved item" }), item(5, "p2", { state: "clarify", agent_working: false })],
    listed: true,
    seen: { "q\n5": 1 },
    state: { view: { session: "b9" } },
  });
  localStorage.setItem("selection", JSON.stringify({ project: "p1", view: null, brief: 12 }));
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  await screen.findByRole("heading", { level: 2, name: "The saved item" });
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: null, brief: 12 });
});

test("a project's view on the back end that loads after another project opened is dropped", async () => {
  let load = (_: unknown) => {};
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], state: new Promise((r) => (load = r)) as never });
  select("p1");
  render(<App />);
  await waitFor(() => expect(restored("p1")).toBe(true));
  act(() => followView({ kind: "project", key: "p2" }));
  await act(async () => load({ view: { session: "b9" } }));
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("opening a queue item saves it with the selection", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(12, "p1", { state: "queued", agent_working: false })], listed: true });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  fireEvent.click(await screen.findByText("item 12"));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: 12 }));
});

// The find bar, Cmd/Ctrl+F. jsdom has no CSS Custom Highlight API, no checkVisibility and no scrollIntoView; these
// stand-ins record what the bar asks of them. An element with the class "hidden", or inside one, is not visible.
describe("FindBar", () => {
  class FakeHighlight {
    ranges: Range[];
    clear = vi.fn();
    constructor(...ranges: Range[]) {
      this.ranges = ranges;
    }
  }
  let highlights: Map<string, FakeHighlight>;
  let scrolled: { el: Element; arg: unknown }[];
  beforeEach(() => {
    highlights = new Map();
    vi.spyOn(highlights, "set");
    vi.spyOn(highlights, "delete");
    scrolled = [];
    vi.stubGlobal("Highlight", FakeHighlight);
    vi.stubGlobal("CSS", { highlights });
    Element.prototype.checkVisibility = function (this: Element) {
      return !this.closest(".hidden");
    };
    Element.prototype.scrollIntoView = function (this: Element, arg?: unknown) {
      scrolled.push({ el: this, arg });
    } as Element["scrollIntoView"];
  });
  // Unmount while the stand-ins are still in place: the bar clears its marks on the way out.
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
    delete (Element.prototype as Partial<Element>).checkVisibility;
    delete (Element.prototype as Partial<Element>).scrollIntoView;
    document.body.innerHTML = "";
  });

  const page = (html: string) => {
    const div = document.createElement("div");
    div.id = "page";
    div.innerHTML = html;
    document.body.append(div);
    return div;
  };
  const input = () => screen.getByLabelText("Find on screen") as HTMLInputElement;
  const type = (text: string) => fireEvent.change(input(), { target: { value: text } });
  const count = () => document.querySelector(".find-bar [aria-live]")!.textContent;
  const marked = () => highlights.get("find")!.ranges.map((r) => `${r.startContainer.parentElement!.id}:${r.startOffset}-${r.endOffset}`);
  const press = (key: string, shiftKey = false) => fireEvent.keyDown(input(), { key, shiftKey });

  test("focuses and selects the input on open and again on each shortcut press", () => {
    const { rerender } = render(<FindBar focus={1} onClose={() => {}} />);
    type("abc");
    expect(document.activeElement).toBe(input());
    expect([input().selectionStart, input().selectionEnd]).toEqual([3, 3]);
    input().blur();
    rerender(<FindBar focus={2} onClose={() => {}} />);
    expect(document.activeElement).toBe(input());
    expect([input().selectionStart, input().selectionEnd]).toEqual([0, 3]);
  });

  test("shows nothing and marks nothing while the query is empty", () => {
    page(`<p id="a">apple</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    expect(count()).toBe("");
    expect(highlights.set).not.toHaveBeenCalled();
    expect(highlights.delete).toHaveBeenCalledWith("find");
  });

  test("marks every case-insensitive match in visible page text, not overlapping, and counts them", () => {
    page(`<p id="a">Apple apPle</p><p id="b">aaaa</p><p id="c">pineapple</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("APPLE");
    expect(count()).toBe("3 matches");
    expect(marked()).toEqual(["a:0-5", "a:6-11", "c:4-9"]);
    type("aa");
    expect(marked()).toEqual(["b:0-2", "b:2-4"]);
    expect(count()).toBe("2 matches");
  });

  test("says match for one and matches for none", () => {
    page(`<p id="a">kiwi</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("kiwi");
    expect(count()).toBe("1 match");
    type("mango");
    expect(count()).toBe("0 matches");
    expect(marked()).toEqual([]);
  });

  test("skips the bar itself, scripts, styles, terminal helpers and hidden text", () => {
    page(
      `<p id="a">plum</p><script>plum</script><style>plum{}</style><div class="xterm-helpers"><span>plum</span></div>` +
        `<div class="xterm-accessibility"><span>plum</span></div><div class="hidden"><span>plum</span></div>`,
    );
    render(<FindBar focus={1} onClose={() => {}} />);
    type("Find");
    expect(count()).toBe("0 matches");
    type("plum");
    expect(marked()).toEqual(["a:0-4"]);
  });

  test("Enter steps forward through the matches and wraps, scrolling each into the middle", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    expect(count()).toBe("1 of 3");
    press("Enter");
    press("Enter");
    expect(count()).toBe("3 of 3");
    press("Enter");
    expect(count()).toBe("1 of 3");
    expect(scrolled.map((s) => s.el.id)).toEqual(["a", "b", "c", "a"]);
    expect(scrolled[0].arg).toEqual({ block: "center" });
  });

  test("Shift+Enter steps backward and wraps", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    press("Enter", true);
    expect(count()).toBe("3 of 3");
    press("Enter", true);
    expect(count()).toBe("2 of 3");
    expect(scrolled.map((s) => s.el.id)).toEqual(["a", "c", "b"]);
  });

  test("Shift+Enter before any step goes to the second match from the end", () => {
    page(`<p id="a">fig</p><p id="b">fig</p><p id="c">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter", true);
    expect(count()).toBe("2 of 3");
  });

  test("Enter with no matches does nothing", () => {
    page(`<p id="a">fig</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    press("Enter");
    expect(count()).toBe("");
    type("date");
    press("Enter");
    expect(count()).toBe("0 matches");
    expect(scrolled).toEqual([]);
  });

  test("a new query forgets the current match", () => {
    page(`<p id="a">fig</p><p id="b">figs</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("fig");
    press("Enter");
    type("figs");
    expect(count()).toBe("1 match");
  });

  test("Escape and the close button close the bar; other keys do not", () => {
    const onClose = vi.fn();
    render(<FindBar focus={1} onClose={onClose} />);
    press("a");
    expect(onClose).not.toHaveBeenCalled();
    press("Escape");
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Close find" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  test("clearing the query or closing the bar clears and removes the marks", () => {
    page(`<p id="a">lime</p>`);
    const { unmount } = render(<FindBar focus={1} onClose={() => {}} />);
    type("lime");
    const first = highlights.get("find")!;
    type("lim");
    expect(first.clear).toHaveBeenCalledTimes(1);
    const second = highlights.get("find")!;
    type("");
    expect(second.clear).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
    expect(count()).toBe("");
    type("lime");
    const third = highlights.get("find")!;
    unmount();
    expect(third.clear).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
  });

  test("finds again 150 ms after the last change to the page's text, but not for its own count", async () => {
    vi.useFakeTimers();
    const p = page(`<p id="a">pear</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    expect(highlights.set).toHaveBeenCalledTimes(1);
    // The count changing inside the bar alone.
    document.querySelector(".find-bar [aria-live]")!.append("!");
    await act(async () => {});
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(100));
    p.insertAdjacentHTML("beforeend", `<p id="c">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(149));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    act(() => vi.advanceTimersByTime(1));
    expect(highlights.set).toHaveBeenCalledTimes(2);
    expect(marked()).toEqual(["a:0-4", "b:0-4", "c:0-4"]);
    expect(count()).toBe("3 matches");
  });

  test("stops watching the page once the query changes or the bar closes", async () => {
    vi.useFakeTimers();
    const p = page(`<p id="a">pear</p>`);
    const { unmount } = render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    type("");
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="c">pear</p>`);
    await act(async () => {});
    unmount();
    p.insertAdjacentHTML("beforeend", `<p id="d">pear</p>`);
    await act(async () => {});
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(2);
  });

  // A timer that fires after the bar stopped watching, as when the clear arrives too late, finds nothing again.
  test("a find timer that fires after the query changed does nothing", async () => {
    vi.useFakeTimers();
    vi.stubGlobal("clearTimeout", () => {});
    const p = page(`<p id="a">pear</p>`);
    render(<FindBar focus={1} onClose={() => {}} />);
    type("pear");
    p.insertAdjacentHTML("beforeend", `<p id="b">pear</p>`);
    await act(async () => {});
    type("");
    act(() => vi.advanceTimersByTime(1000));
    expect(highlights.set).toHaveBeenCalledTimes(1);
    expect(highlights.has("find")).toBe(false);
  });
});

test("the default right-click menu is blocked, but a project row still opens its own", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  render(<App />);
  await screen.findAllByText("Alpha");
  expect(fireEvent.contextMenu(document.body)).toBe(false);
  fireEvent.contextMenu(rowOf("Alpha"));
  expect(screen.getByRole("menu").getAttribute("aria-label")).toBe("Actions for Alpha");
});

// Unarchive, Production quality, Automatic account switching and the project settings dialog's account and Dependabot
// changes: each shows at once, disables the project's controls while its command runs, gives way to the next list
// load, and an error puts the project back with its message.
describe("project actions", () => {
  const ACTIONS = ["unarchive_project", "set_project_production", "set_project_automatic", "set_project_account", "set_project_dependabot_prs"];
  // A promise the test settles by hand, for what shows while a command is still running.
  function later() {
    let resolve!: (v: unknown) => void;
    let reject!: (e: unknown) => void;
    const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)));
    return { promise, resolve, reject };
  }
  // The running call of each project command, by name.
  let pending: Record<string, ReturnType<typeof later>> = {};
  // Serves `b`, with each project command left running until the test settles it, and the settings dialog's commands.
  function serveActions(b: Backend) {
    serve(b);
    const base = vi.mocked(invoke).getMockImplementation()!;
    pending = {};
    vi.mocked(invoke).mockImplementation(async (cmd, args) => {
      if (ACTIONS.includes(cmd)) return (pending[cmd] = later()).promise;
      if (cmd === "get_project_settings") return { instructions: "" };
      if (cmd === "list_claude_accounts") return [{ name: "work", kind: "claude" }];
      if (cmd === "save_project_settings") return null;
      return base(cmd, args);
    });
    return b;
  }
  const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
  const lists = () => calls("list_projects").length;
  // Settles `cmd`'s call, and waits for the list load it starts.
  async function settleCall(cmd: string, how: (p: ReturnType<typeof later>) => void) {
    const before = lists();
    await act(async () => how(pending[cmd]));
    await waitFor(() => expect(lists()).toBeGreaterThan(before));
    await act(async () => {});
  }
  const rowLi = (name: string) => rowOf(name).closest("li")!;
  const qualitySwitch = () => screen.getByRole("switch", { name: "Production quality" });
  const automatic = () => screen.getByRole("menuitemcheckbox", { name: "Automatic account switching" });
  const openActions = (name: string) => fireEvent.click(screen.getByRole("button", { name: `Actions for ${name}` }));

  beforeEach(() => {
    // jsdom has no modal dialogs; close fires `close` as a browser does.
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    };
  });

  test("Settings (shortcut first) and Pair phone share one row below Archived's own row", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    const actions = document.querySelector(".sidebar-actions") as HTMLElement;
    expect(Array.from(actions.querySelectorAll("button")).map((b) => b.textContent?.trim())).toEqual([`${actions.querySelector("kbd")?.textContent} Settings`, "Pair phone"]);
    expect(screen.getByRole("button", { name: "Archived" }).closest(".archived")?.contains(actions)).toBe(false);
  });

  test("Unarchive moves the project to the list at once, busy until its command ends, and the next load keeps it there", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha"), project("p2", "Beta", { archived: true })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "Archived" }));
    fireEvent.click(screen.getByRole("button", { name: "Unarchive Beta" }));
    expect(calls("unarchive_project")).toEqual([{ id: "p2" }]);
    expect(rowLi("Beta").getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByRole("button", { name: "Unarchive Beta" })).toBeNull();
    b.projects = [project("p1", "Alpha"), project("p2", "Beta")];
    await settleCall("unarchive_project", (p) => p.resolve(null));
    expect(rowLi("Beta").hasAttribute("aria-busy")).toBe(false);
    expect(screen.queryByRole("button", { name: "Unarchive Beta" })).toBeNull();
  });

  test("a refused Unarchive puts the project back under Archived with its message; a later one clears it", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha"), project("p2", "Beta", { archived: true })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "Archived" }));
    fireEvent.click(screen.getByRole("button", { name: "Unarchive Beta" }));
    await settleCall("unarchive_project", (p) => p.reject("No such project"));
    const button = screen.getByRole("button", { name: "Unarchive Beta" }) as HTMLButtonElement;
    expect(button.disabled).toBe(false);
    expect(screen.getByText("No such project").id).toBe("unarchive-p2-error");
    expect(button.getAttribute("aria-describedby")).toBe("unarchive-p2-error");
    fireEvent.click(button);
    b.projects = [project("p1", "Alpha"), project("p2", "Beta")];
    await settleCall("unarchive_project", (p) => p.resolve(null));
    expect(screen.queryByText("No such project")).toBeNull();
  });

  test("Production quality flips at once and ignores clicks while it saves; the next load shows the saved value", async () => {
    const b = serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(qualitySwitch());
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
    expect(qualitySwitch().getAttribute("aria-disabled")).toBe("true");
    expect(rowLi("Alpha").getAttribute("aria-busy")).toBe("true");
    fireEvent.click(qualitySwitch());
    expect(calls("set_project_production")).toEqual([{ id: "p1", production: true }]);
    b.projects = [project("p1", "Alpha", { production: true })];
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
    expect(qualitySwitch().hasAttribute("aria-disabled")).toBe(false);
    // The load replaces the change: a list that says otherwise wins.
    fireEvent.click(qualitySwitch());
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("false");
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("true");
  });

  test("a refused Production quality change puts the switch back and shows the message until a later change saves", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(qualitySwitch());
    await settleCall("set_project_production", (p) => p.reject("Database locked"));
    expect(qualitySwitch().getAttribute("aria-checked")).toBe("false");
    expect(screen.getByText("Database locked")).toBeTruthy();
    fireEvent.click(qualitySwitch());
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(screen.queryByText("Database locked")).toBeNull();
  });

  test("the phone menu's Production quality flips at once and ignores clicks while it saves", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    const item = () => screen.getByRole("menuitemcheckbox", { name: "Production quality" });
    fireEvent.click(item());
    expect(item().getAttribute("aria-checked")).toBe("true");
    expect(item().getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(item());
    expect(calls("set_project_production")).toHaveLength(1);
    await settleCall("set_project_production", (p) => p.resolve(null));
    expect(item().hasAttribute("aria-disabled")).toBe(false);
  });

  test("Automatic account switching flips at once, disables the project's menu while it saves, and a refusal puts it back", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    openActions("Alpha");
    fireEvent.click(automatic());
    expect(calls("set_project_automatic")).toEqual([{ id: "p1", on: true }]);
    expect(automatic().getAttribute("aria-checked")).toBe("true");
    expect(automatic().getAttribute("aria-disabled")).toBe("true");
    expect(screen.getAllByRole("menuitem").every((m) => m.getAttribute("aria-disabled") === "true")).toBe(true);
    expect(rowLi("Alpha").getAttribute("aria-busy")).toBe("true");
    await settleCall("set_project_automatic", (p) => p.reject("No account"));
    expect(automatic().getAttribute("aria-checked")).toBe("false");
    expect(automatic().hasAttribute("aria-disabled")).toBe(false);
    expect(screen.getByText("No account")).toBeTruthy();
  });

  // Opens Alpha's settings dialog and waits for its accounts.
  async function openSettings() {
    openActions("Alpha");
    fireEvent.click(screen.getByRole("menuitem", { name: "Project settings…" }));
    await screen.findByRole("option", { name: "work" });
  }
  const accountPicker = () => screen.getByRole("combobox", { name: /^Account/ }) as HTMLSelectElement;
  const dependabot = () => screen.getByRole("checkbox", { name: /Show Dependabot/ }) as HTMLInputElement;
  const save = () => fireEvent.click(screen.getByRole("button", { name: "Save" }));
  const accountTag = () => rowOf("Alpha").querySelector(".account-tag")?.textContent ?? null;

  test("a new account shows on the project at once, with the picker disabled until it saves, and the dialog closes", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    select("p1");
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "work" } });
    save();
    await waitFor(() => expect(calls("set_project_account")).toEqual([{ id: "p1", account: "work" }]));
    expect(accountTag()).toBe("work");
    expect(accountPicker().disabled).toBe(true);
    expect(dependabot().disabled).toBe(true);
    await settleCall("set_project_account", (p) => p.resolve(null));
    expect(document.querySelector("dialog.settings")).toBeNull();
  });

  test("a refused account change puts the project back and shows the message in the dialog", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(accountTag()).toBe("work");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "" } });
    save();
    await waitFor(() => expect(calls("set_project_account")).toHaveLength(1));
    expect(accountTag()).toBeNull();
    await settleCall("set_project_account", (p) => p.reject("There is no saved account named x."));
    expect(screen.getByText("There is no saved account named x.")).toBeTruthy();
    expect(accountTag()).toBe("work");
    expect(accountPicker().disabled).toBe(false);
  });

  test("the account under a project's name names its provider in the tooltip", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "ds", account_kind: "deepseek" }), project("p2", "Beta", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(rowOf("Alpha").querySelector(".account-tag")?.getAttribute("title")).toBe("On the DeepSeek account ds");
    expect(rowOf("Beta").querySelector(".account-tag")?.getAttribute("title")).toBe("On the Claude account work");
  });

  test("choosing Automatic in the dialog turns the menu's switch on at once", async () => {
    serveActions({ projects: [project("p1", "Alpha", { account: "work" })] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "@auto" } });
    save();
    await waitFor(() => expect(calls("set_project_account")).toEqual([{ id: "p1", account: "@auto" }]));
    expect(accountTag()).toBeNull();
    openActions("Alpha");
    expect(automatic().getAttribute("aria-checked")).toBe("true");
  });

  test("a Dependabot change disables its switch until it saves, then the dialog closes; a refusal shows its message", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.click(dependabot());
    save();
    await waitFor(() => expect(calls("set_project_dependabot_prs")).toEqual([{ id: "p1", on: true, overrides: {} }]));
    expect(dependabot().disabled).toBe(true);
    expect(dependabot().checked).toBe(true);
    await settleCall("set_project_dependabot_prs", (p) => p.reject("Database locked"));
    expect(screen.getByText("Database locked")).toBeTruthy();
    expect(dependabot().disabled).toBe(false);
    save();
    await waitFor(() => expect(calls("set_project_dependabot_prs")).toHaveLength(2));
    await settleCall("set_project_dependabot_prs", (p) => p.resolve(null));
    expect(document.querySelector("dialog.settings")).toBeNull();
  });

  test("saving the dialog while another change runs on the project says so and keeps the dialog open", async () => {
    serveActions({ projects: [project("p1", "Alpha")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    await openSettings();
    fireEvent.change(accountPicker(), { target: { value: "work" } });
    openActions("Alpha");
    fireEvent.click(automatic());
    save();
    expect(await screen.findByText("Another change to this project is still saving.")).toBeTruthy();
    expect(calls("set_project_account")).toEqual([]);
    expect(document.querySelector("dialog.settings")).not.toBeNull();
  });
});

test("someone invited to read sees the banner, and the window marked read-only with the chip in the project's bar", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], me: GUEST_ME });
  const { container } = render(<App />);
  await screen.findByText(/You're viewing Will's Harness on wills-mbp/);
  expect(container.querySelector(".app")!.classList.contains("read-only")).toBe(true);
  expect(await screen.findByText("Read only", { selector: ".read-only-chip" })).toBeTruthy();
});

test("the owner's window has no banner and is not marked read-only", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")] });
  const { container } = render(<App />);
  await screen.findAllByText("Alpha");
  expect(container.querySelector(".app")!.classList.contains("read-only")).toBe(false);
  expect(container.querySelector(".read-only-banner")).toBeNull();
  expect(container.querySelector(".read-only-chip")).toBeNull();
});

// The mock's four chats, about `contexts`: Queue jump (Daniel and Priya invited), Billing launch (Daniel invited),
// Site copy (nobody) and Weekly review, whose context is All (nobody), as `me` sees them.
function chatsFor(me: Whoami, contexts = [["p1"], ["p1", "p2"], ["p3"]], sharing = true) {
  const s = makeShared(me, PEOPLE, undefined, CHATS.map((c, i) => ({ ...c, info: { ...c.info, projects: contexts[i] ?? [] } })));
  s.sharing = sharing;
  return s;
}
const called = (cmd: string) => vi.mocked(invoke).mock.calls.some(([c]) => c === cmd);
const THREE = [project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma")];
const listed = (name: string) => screen.queryAllByText(name).some((e) => e.matches("button.name"));

test("the owner has the chats under the queue, a tab each", async () => {
  select("p1");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Queue jump", "Billing launch", "Site copy", "Weekly review"]);
});

test("with sharing switched off the owner has no chat and no Collaborate button", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], shared: chatsFor(OWNER_ME, undefined, false) });
  render(<App />);
  await waitFor(() => expect(called("list_chats")).toBe(true));
  await screen.findAllByText("Alpha");
  expect(document.getElementById("chat")).toBeNull();
  expect(screen.queryByRole("button", { name: /^Collaborate/ })).toBeNull();
});

test("while a chat is open the sidebar lists only its projects, and minimising the chat lists them all", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, true, false]);
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  expect(listed("Gamma")).toBe(true);
  expect(screen.queryByText(/^Projects in Billing launch/)).toBeNull();
});

test("a saved selection outside the open chat moves to the chat's first project, in the main pane and the queue", async () => {
  select("p3");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, queue: [queued(8, "p1"), queued(9, "p3")], listed: true, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  expect(screen.getAllByRole("button", { name: "Queue of Alpha" }).length).toBeGreaterThan(0);
  await screen.findByText("item 8");
  expect(screen.queryByText("item 9")).toBeNull();
});

test("minimised, any project can be picked; opening the chat again moves back to the project it showed", async () => {
  select("p2");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.click(screen.getAllByText("Gamma").find((e) => e.matches("button.name"))!);
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p3", view: null, brief: null });
  fireEvent.click(screen.getByRole("button", { name: /^Collaborate/ }));
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
});

test("opening a chat again with nothing saved for it moves a project outside it to the chat's first project", async () => {
  select("p3");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  localStorage.removeItem("chatShown");
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.click(screen.getAllByText("Gamma").find((e) => e.matches("button.name"))!);
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  fireEvent.click(screen.getByRole("button", { name: /^Collaborate/ }));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
});

test("an owner whose open chat has no projects keeps the project shown", async () => {
  select("p2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME, [[]]) });
  render(<App />);
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  await act(async () => {});
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("projects cannot be dragged into a new order while the sidebar lists only a chat's projects", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
  const list = screen.getByRole("list", { name: "Projects" });
  list.setPointerCapture = vi.fn();
  const name = list.querySelector("li.row[data-id='p1'] .row-main .name")!;
  fireEvent.pointerDown(name, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector(".dragging")).toBeNull();
  fireEvent.pointerUp(list);
  fireEvent.click(screen.getByRole("button", { name: "Collaborate" }));
  fireEvent.pointerDown(list.querySelector("li.row[data-id='p1'] .row-main .name")!, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("dragging");
  fireEvent.pointerCancel(list);
});

test("while an All chat is open the sidebar lists every project and they can be dragged into a new order", async () => {
  select("p1");
  localStorage.setItem("chatTab", "4");
  serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
  render(<App />);
  await screen.findByRole("button", { name: "Chat context: All projects" });
  expect([listed("Alpha"), listed("Beta"), listed("Gamma")]).toEqual([true, true, true]);
  expect(document.querySelector(".chat-focus")).toBeNull();
  const list = screen.getByRole("list", { name: "Projects" });
  list.setPointerCapture = vi.fn();
  fireEvent.pointerDown(list.querySelector("li.row[data-id='p1'] .row-main .name")!, { button: 0, clientY: 0, pointerType: "mouse" });
  fireEvent.pointerMove(list, { buttons: 1, clientY: 50, pointerType: "mouse" });
  expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("dragging");
  fireEvent.pointerCancel(list);
});

describe("the agent work line", () => {
  // Each entry of the project list 20px tall, one under the other, so a pointer's height picks where a drag lands.
  const stack = () =>
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const i = [...(this.parentElement?.children ?? [])].indexOf(this);
      return { top: i * 20, height: 20 } as DOMRect;
    });
  const entries = () => [...screen.getByRole("list", { name: "Projects" }).children].map((li) => li.getAttribute("data-id"));
  // Presses `from` and lets go at height `y` in the project list.
  function drag(from: Element, y: number) {
    const list = screen.getByRole("list", { name: "Projects" });
    list.setPointerCapture = vi.fn();
    fireEvent.pointerDown(from, { button: 0, clientY: 0, pointerType: "mouse" });
    fireEvent.pointerMove(list, { buttons: 1, clientY: y, pointerType: "mouse" });
    fireEvent.pointerUp(list);
  }
  // A back end that keeps the order and the line it is given, as reorder_projects does.
  function reordering(projects: Project[]) {
    const b: Backend = { projects };
    b.more = {
      reorder_projects: ({ ids, below }) => {
        b.projects = [
          ...(ids as string[]).map((id) => ({ ...projects.find((p) => p.id === id)!, below_line: (below as string[]).includes(id) })),
        ];
        return null;
      },
    };
    return b;
  }

  test("sits under the last project until a project is put below it", async () => {
    serve({ projects: THREE });
    render(<App />);
    await screen.findAllByText("Gamma");
    expect(entries()).toEqual(["p1", "p2", "p3", "__agent_line__"]);
    expect(screen.getByText("agent work line").closest("li")!.className).toBe("agent-line");
  });

  test("draws the projects below the line after it", async () => {
    serve({ projects: [project("p1", "Alpha", { below_line: true }), project("p2", "Beta")] });
    render(<App />);
    await screen.findAllByText("Alpha");
    expect(entries()).toEqual(["p2", "__agent_line__", "p1"]);
  });

  test("dragging the line above a project puts that project below it, and saves the order with it", async () => {
    stack();
    serve(reordering(THREE));
    render(<App />);
    await screen.findAllByText("Gamma");
    const line = document.querySelector("li.agent-line")!;
    drag(line.querySelector(".agent-line-label")!, 45);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p1", "p2", "p3"], below: ["p3"] });
    expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]);
    await waitFor(() => expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]));
  });

  test("dragging a project across the line moves it below the line, and back above it", async () => {
    stack();
    serve(reordering([project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma", { below_line: true })]));
    render(<App />);
    await screen.findAllByText("Gamma");
    const list = screen.getByRole("list", { name: "Projects" });
    drag(list.querySelector("li.row[data-id='p1'] .row-main .name")!, 1000);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p2", "p3", "p1"], below: ["p3", "p1"] });
    await waitFor(() => expect(entries()).toEqual(["p2", "__agent_line__", "p3", "p1"]));
    drag(list.querySelector("li.row[data-id='p1'] .row-main .name")!, 5);
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("reorder_projects", { ids: ["p1", "p2", "p3"], below: ["p3"] });
    await waitFor(() => expect(entries()).toEqual(["p1", "p2", "__agent_line__", "p3"]));
  });

  test("marks where a dragged line will land, and dropping it where it was saves nothing", async () => {
    stack();
    serve(reordering(THREE));
    render(<App />);
    await screen.findAllByText("Gamma");
    const list = screen.getByRole("list", { name: "Projects" });
    list.setPointerCapture = vi.fn();
    fireEvent.pointerDown(list.querySelector(".agent-line-label")!, { button: 0, clientY: 70, pointerType: "mouse" });
    fireEvent.pointerMove(list, { buttons: 1, clientY: 5, pointerType: "mouse" });
    expect(list.querySelector("li.agent-line")!.className).toBe("agent-line dragging");
    expect(list.querySelector("li.row[data-id='p1']")!.className).toContain("drop-before");
    fireEvent.pointerMove(list, { buttons: 1, clientY: 75, pointerType: "mouse" });
    expect(list.querySelector(".drop-before, .drop-after")).toBeNull();
    fireEvent.pointerUp(list);
    expect(called("reorder_projects")).toBe(false);
  });

  test("the line is hidden while the sidebar lists only a chat's projects", async () => {
    select("p1");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await screen.findByText("Projects in Billing launch. Minimise the chat to see them all.");
    expect(screen.queryByText("agent work line")).toBeNull();
  });
});

test("a paused project has a pause mark before its name, which shows once its queue is paused", async () => {
  select("p1");
  const b: Backend = { projects: [project("p1", "Alpha"), project("p2", "Beta", { paused: true })] };
  b.more = {
    set_queue_paused: ({ on }) => {
      b.projects = [{ ...b.projects[0], paused: on as boolean }, b.projects[1]];
      return null;
    },
  };
  serve(b);
  render(<App />);
  const beta = (await screen.findAllByText("Beta")).find((e) => e.matches("button.name"))!;
  expect(beta.firstElementChild!.getAttribute("aria-label")).toBe("Queue paused: no new item starts");
  const alpha = screen.getAllByText("Alpha").find((e) => e.matches("button.name"))!;
  expect(alpha.querySelector(".paused-icon")).toBeNull();
  fireEvent.click(await screen.findByRole("button", { name: "Pause the queue" }));
  await waitFor(() => expect(alpha.firstElementChild!.matches(".paused-icon")).toBe(true));
});

test("a pause that fails does not load the projects again", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], more: { set_queue_paused: () => Promise.reject("no") } });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Pause the queue" }));
  const loads = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_projects").length;
  const before = loads();
  await waitFor(() => expect(called("set_queue_paused")).toBe(true));
  await act(async () => {});
  expect(loads()).toBe(before);
});

test("a guest in an All chat reads any project the server gives, and keeps the one shown", async () => {
  select("p3");
  localStorage.setItem("chatTab", "4");
  const s = chatsFor(GUEST_ME);
  s.chats[3].invited = [GUEST_ME.login];
  serve({ projects: THREE, me: GUEST_ME, shared: s });
  render(<App />);
  await screen.findByRole("button", { name: "Chat context: All projects" });
  expect(stored()).toEqual({ project: "p3", view: null, brief: null });
});

test("a project a guest picks from the chat's context opens in the main pane", async () => {
  select("p1");
  localStorage.setItem("chatTab", "2");
  serve({ projects: THREE, me: GUEST_ME, shared: chatsFor(GUEST_ME) });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Chat context: Alpha, Beta" }));
  fireEvent.click(within(document.querySelector("dialog[aria-labelledby='chat-projects-title']")!).getByRole("button", { name: "Beta" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
});

test("a view the chat's Claude shows opens: a project, its metrics, a pull request in the project with its folder or in the one shown, and an item", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  select("p1");
  serve({ projects: THREE, queue: [item(8, "p3")], listed: true });
  render(<App />);
  await waitFor(() => expect(called("list_all_queue")).toBe(true));
  act(() => followView({ kind: "project", key: "p2" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
  act(() => followView({ kind: "project", key: "gone" }));
  act(() => followView({ kind: "metrics", key: "p1" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: { session: "project", metrics: true }, brief: null }));
  act(() => followView({ kind: "pr", key: "/p2/sub#7" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 7, cwd: "/p2/sub" }, brief: null }));
  act(() => followView({ kind: "pr", key: "/elsewhere#8" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 8, cwd: "/elsewhere" }, brief: null }));
  act(() => followView({ kind: "brief", key: "8" }));
  await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: 8 }));
});

test("a pull request the chat's Claude shows opens nothing when no project has its folder and none is shown", async () => {
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  act(() => followView({ kind: "pr", key: "/elsewhere#8" }));
  expect(stored()).toEqual({ project: null, view: null, brief: null });
});

test("a guest has no sidebar and reads only the open chat's projects; when the project leaves the chat its pane closes", async () => {
  select("p3");
  const s = chatsFor(GUEST_ME);
  serve({ projects: THREE, me: GUEST_ME, shared: s });
  const { container } = render(<App />);
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  expect(container.querySelector(".app")!.classList.contains("guest")).toBe(true);
  expect(container.querySelector(".sidebar")).toBeNull();
  await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
  s.chats[0].info.projects = [];
  fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() => expect(stored()).toEqual({ project: null, view: null, brief: null }));
  expect(screen.getByText("Pick a project in the chat.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Open the chat" }));
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
});

test("on the phone a guest opens the chat from the top bar, as a drawer, and a link out of it leaves Back to chat", async () => {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    select("p1");
    serve({ projects: [project("p1", "Alpha")], me: GUEST_ME, shared: chatsFor(GUEST_ME) });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Collaborate, 8 unread" }));
    const chat = document.getElementById("chat")!;
    expect(chat.className).toBe("chat drawer");
    expect(document.querySelector("#queue #chat")).toBeNull();
    const link = screen.getByRole("link", { name: "T103" });
    link.addEventListener("click", (e) => e.preventDefault());
    fireEvent.click(link);
    expect(document.getElementById("chat")).toBeNull();
    // Back to chat closes the queue drawer with history.back(), whose popstate jsdom fires later: wait for it here, or it
    // lands in the next test and moves that test's selection to the page this one left in the history.
    const closed = new Promise((r) => window.addEventListener("popstate", r, { once: true }));
    fireEvent.click(screen.getByRole("button", { name: "‹ Back to chat" }));
    expect(document.getElementById("chat")).not.toBeNull();
    // Queue jump is open and read; Billing launch's three lines are still unread.
    expect(screen.getByRole("button", { name: "Collaborate, 3 unread" })).toBeTruthy();
    await closed;
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
});

// Chat switches: the tabs of the open chats, and the queue item open in the main pane.
// A tab's name is the chat's title, then "N unread" while it has unread lines (jsdom leaves out the space).
const tab = async (title: string) => fireEvent.click(await screen.findByRole("tab", { name: (name) => name === title || /^ ?\d+ unread$/.test(name.slice(title.length)) && name.startsWith(title) }));
const openRow = () => document.querySelector(".queue-item.open")?.textContent ?? null;
const queued = (id: number, project_id: string) => item(id, project_id, { state: "queued", agent_working: false });

describe("switching chats", () => {
  beforeEach(() => {
    // jsdom has no modal dialogs; the chat's context opens in one.
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
  });

  test("the queue and pane move to the new chat's project, and back to the project and item the old chat showed", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, queue: [queued(8, "p2"), queued(9, "p3")], listed: true, shared: chatsFor(OWNER_ME) });
    render(<App />);
    fireEvent.click(await screen.findByText("item 8"));
    await waitFor(() => expect(openRow()).toContain("item 8"));
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await screen.findByText("item 9");
    expect(openRow()).toBeNull();
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 8 }));
    expect(openRow()).toContain("item 8");
  }, 15000);

  test("the project shown when the chats first read is the one the first chat shows again", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
  });

  test("a project picked by hand while a chat is open stays when the chat reads again", async () => {
    select("p1");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME) });
    render(<App />);
    await screen.findByRole("button", { name: "Chat context: Alpha, Beta" });
    fireEvent.click(screen.getAllByText("Beta").find((e) => e.matches("button.name"))!);
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    const reads = vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length;
    fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length).toBeGreaterThan(reads));
    expect(stored()).toEqual({ project: "p2", view: null, brief: null });
  });

  test("the item open in the same project and view closes on a switch and opens again on the way back", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    serve({ projects: THREE, queue: [queued(8, "p1")], listed: true, shared: chatsFor(OWNER_ME) });
    render(<App />);
    fireEvent.click(await screen.findByText("item 8"));
    await waitFor(() => expect(openRow()).toContain("item 8"));
    await tab("Billing launch");
    await waitFor(() => expect(openRow()).toBeNull());
    expect(stored()).toEqual({ project: "p1", view: null, brief: null });
    await tab("Queue jump");
    await waitFor(() => expect(openRow()).toContain("item 8"));
  });

  test("the owner keeps the project shown when the new chat has no projects", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    serve({ projects: THREE, shared: chatsFor(OWNER_ME, [["p1"], ["p1", "p2"], []]) });
    render(<App />);
    await screen.findByRole("button", { name: /^Chat context: / });
    await tab("Site copy");
    await waitFor(() => expect(screen.getByRole("tab", { name: "Site copy" }).getAttribute("aria-selected")).toBe("true"));
    expect(stored()).toEqual({ project: "p2", view: null, brief: null });
  });

  test("an All chat opens the first project, and a project the chat showed that has left it is not shown again", async () => {
    select("p2");
    localStorage.setItem("chatTab", "2");
    const s = chatsFor(OWNER_ME);
    serve({ projects: THREE, shared: s });
    render(<App />);
    await screen.findByRole("button", { name: /^Chat context: / });
    await tab("Weekly review");
    await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
    // Billing launch drops Beta; a message sent makes the chats read again.
    s.chats[1].info.projects = ["p3"];
    const reads = vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length;
    fireEvent.change(screen.getByRole("textbox", { name: "Message" }), { target: { value: "hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_chats").length).toBeGreaterThan(reads));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
  });

  test("with nothing shown in it yet, a chat opens the view its Claude last showed when that is in the chat", async () => {
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(OWNER_ME, [["p1"], ["p1", "p2"], ["p3"]]);
    s.chats[1].info.view = { kind: "project", key: "p2" };
    s.chats[2].info.view = { kind: "project", key: "p1" };
    s.chats[3].info.view = { kind: "brief", key: "8" };
    serve({ projects: THREE, queue: [queued(8, "p3")], listed: true, shared: s });
    render(<App />);
    await waitFor(() => expect(called("list_all_queue")).toBe(true));
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    await tab("Site copy");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: null }));
    await tab("Weekly review");
    await waitFor(() => expect(stored()).toEqual({ project: "p3", view: null, brief: 8 }));
    await waitFor(() => expect(openRow()).toContain("item 8"));
  });

  test("a guest switching chats moves to the new chat's project and back", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(GUEST_ME, [["p1"], ["p2"]]);
    serve({ projects: THREE, me: GUEST_ME, shared: s });
    render(<App />);
    await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
    expect(stored()).toEqual({ project: "p1", view: null, brief: null });
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: null }));
    await tab("Queue jump");
    await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: null }));
  });

  test("a guest whose chat has no projects shows none from the start", async () => {
    select(null);
    serve({ projects: THREE, me: GUEST_ME, shared: chatsFor(GUEST_ME, [[]]) });
    render(<App />);
    await screen.findByText("Pick a project in the chat.");
    expect(stored()).toEqual({ project: null, view: null, brief: null });
  });

  test("a guest switching to a chat with no projects shows none", async () => {
    select("p1");
    localStorage.setItem("chatTab", "1");
    const s = chatsFor(GUEST_ME, [["p1"], []]);
    serve({ projects: THREE, me: GUEST_ME, shared: s });
    render(<App />);
    await waitFor(() => expect(document.querySelector("#queue > #chat")).not.toBeNull());
    await tab("Billing launch");
    await waitFor(() => expect(stored()).toEqual({ project: null, view: null, brief: null }));
  });
});

describe("Add project context", () => {
  beforeEach(() => {
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    };
  });

  // An empty project, whose page offers the Add button; cloning acme/bad fails, and adding /src/locked fails.
  function emptyProject() {
    const contexts: { path: string; tmux_session: null }[] = [];
    serve({
      projects: [project("p1", "Alpha", { project_contexts: contexts })],
      more: {
        repo_suggestions: () => [],
        folder_options: () => ({ location: "/src", folders: [{ name: "a", path: "/src/a" }, { name: "locked", path: "/src/locked" }] }),
        clone_repo: ({ repo }) => {
          if (repo === "acme/bad") throw "clone failed";
          return `/src/${String(repo).split("/")[1]}`;
        },
        add_project_context: ({ path }) => {
          if (path === "/src/locked") throw "not allowed";
          contexts.push({ path: path as string, tmux_session: null });
          return true;
        },
      },
    });
    select("p1");
    render(<App />);
  }
  const lists = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_projects").length;
  const tab = (name: string) => screen.getByRole("tab", { name }).getAttribute("aria-selected");

  test("an empty project's Add a repository or local folder… opens the dialog on Repo, as the + does", async () => {
    emptyProject();
    fireEvent.click(await screen.findByRole("button", { name: "Add a repository or local folder…" }));
    expect(tab("Repo")).toBe("true");
    expect(screen.getByRole("heading", { name: "Add project context" })).toBeTruthy();
  });

  test("an empty project offers no button for adding a Remote Control or cloud session", async () => {
    emptyProject();
    await screen.findByRole("button", { name: "Add a repository or local folder…" });
    expect(screen.queryByRole("button", { name: /Remote Control session/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /cloud session/ })).toBeNull();
  });

  test("the + on a project's Project context heading opens the dialog on Repo", async () => {
    serve({ projects: [project("p1", "Alpha")], more: { repo_suggestions: () => [], folder_options: () => ({ location: "/src", folders: [] }) } });
    select("p1");
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Add project context" }));
    expect(tab("Repo")).toBe("true");
    expect(screen.getByRole("heading", { name: "Add project context" })).toBeTruthy();
  });

  test("Add to project clones each repository, adds each item in order, and loads the projects once at the end", async () => {
    emptyProject();
    fireEvent.click(await screen.findByRole("button", { name: "Add a repository or local folder…" }));
    const field = screen.getByRole("combobox", { name: "Repository" });
    for (const repo of ["acme/good", "acme/bad"]) {
      fireEvent.change(field, { target: { value: repo } });
      fireEvent.click(screen.getByRole("button", { name: "Add to list" }));
    }
    fireEvent.click(screen.getByRole("tab", { name: "Folder" }));
    fireEvent.click(await screen.findByRole("option", { name: "a" }));
    fireEvent.click(screen.getByRole("option", { name: "locked" }));
    const before = lists();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Add to project" })));
    await waitFor(() => expect(lists()).toBe(before + 1));
    const order = vi.mocked(invoke).mock.calls.filter(([c]) => c === "clone_repo" || c === "add_project_context").map(([c, a]) => [c, a]);
    expect(order).toEqual([
      ["clone_repo", { id: "p1", repo: "acme/good" }],
      ["add_project_context", { id: "p1", path: "/src/good" }],
      ["clone_repo", { id: "p1", repo: "acme/bad" }],
      ["add_project_context", { id: "p1", path: "/src/a" }],
      ["add_project_context", { id: "p1", path: "/src/locked" }],
    ]);
    // The two that failed stay on the list with their errors, and the dialog stays open.
    expect(screen.getByText("clone failed")).toBeTruthy();
    expect(screen.getByText("not allowed")).toBeTruthy();
    expect(Array.from(document.querySelectorAll(".staged-name")).map((n) => n.textContent)).toEqual(["acme/bad", "locked"]);
    expect(screen.getAllByText("good").length).toBeGreaterThan(0);
  });
});

test("opening a pull request and then an agent highlights only the row that is open", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(7, "p1", { worker_pane: "%7" })], listed: true, more: { pull_requests: () => [pr(5)], save_collapsed_groups: () => null, save_seen: () => null } });
  select("p1");
  render(<App />);
  const current = () => document.querySelectorAll("aside button.line[aria-current='true'], aside button.item[aria-current='true']");
  const rowButton = (label: RegExp) => screen.getAllByText(label).map((e) => e.closest("button")).find((b) => b?.closest("aside"))!;
  fireEvent.click(await waitFor(() => rowButton(/item 7/)));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  fireEvent.click(rowButton(/item 7/));
  await waitFor(() => expect(rowButton(/item 7/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/#5/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
  fireEvent.click(rowButton(/#5/));
  await waitFor(() => expect(rowButton(/#5/).getAttribute("aria-current")).toBe("true"));
  expect(rowButton(/item 7/).getAttribute("aria-current")).toBeNull();
  expect(current()).toHaveLength(1);
});
