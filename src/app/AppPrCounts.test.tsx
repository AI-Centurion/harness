import { expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { cachePrs, prCache, setWorktrees } from "../util";
import { project, session, pr, item, serve, select, stored, countOf, settle, click } from "./App.helpers";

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

test("a pull request a Harness agent opened counts in its own project, elsewhere only when I review it", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: {
      "/p2": [pr(1, { agentProject: "p2" }), pr(2, { agentProject: "p3" }), pr(3, { agentProject: "p3", reviewer: true })],
    },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("2 things waiting for you: 2 pull requests ready to merge"));
});

test("a pull request an agent opened as a bot account counts in the agent's project only, and one no agent opened does not", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: { "/p2": [pr(1, { involved: false, agentProject: "p2" }), pr(2, { involved: false, agentProject: "p3" }), pr(3, { involved: false })] },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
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

test("a repository set to show none counts none of its pull requests, and one set to show all counts only relevant ones", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { pr_visibility: { "/p2": "none" } }), project("p3", "Gamma", { pr_visibility: { "/p3": "all" } })],
    swept: { "/p2": [pr(1)], "/p3": [pr(1), pr(2, { involved: false })] },
  });
  select("p1");
  render(<App />);
  await settle("Gamma", () => expect(countOf("Gamma")?.text).toBe("1"));
  expect(countOf("Beta")).toBeNull();
});

test("a pull request in a folder several projects share counts only where a queue item is on it", async () => {
  const shared = { project_contexts: [{ path: "/shared", tmux_session: null }] };
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", shared), project("p3", "Gamma", shared)],
    swept: { "/shared": [pr(1, { headRefName: "ticket" }), pr(2)] },
    queue: [item(5, "p3", { branch: "ticket", agent_working: false })],
  });
  select("p1");
  render(<App />);
  await settle("Gamma", () => expect(countOf("Gamma")?.text).toBe("2"));
  expect(countOf("Beta")?.text).toBe("1");
});

test("a ready pull request does not count while an agent on it is mid-turn", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    swept: { "/p2": [pr(1, { headRefName: "busy" }), pr(2, { headRefName: "idle" })] },
    queue: [item(5, "p2", { branch: "busy", state: "talking" }), item(6, "p2", { branch: "idle", agent_working: false })],
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 pull request ready to merge"));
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
