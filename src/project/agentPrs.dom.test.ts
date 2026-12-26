import { expect, test } from "vitest";
import { worker, pr } from "./SessionPanel.helpers";
import { findAgentBranch, findAgentPr, hasWorkingAgent, placeAgents } from "./agentPrs";

const at = (cwd: string, n: number, over = {}) => ({ ...pr(n, over), cwd });
const prs = [at("/a", 1, { url: "https://github.com/o/a/pull/1" }), at("/a", 2), at("/b", 2)];
const repos = [{ cwd: "/b", worktrees: [{ path: "/b-wt", branch: "b2" }], branches: [] }];

test("a queue worker goes to its recorded pull request, by folder or by URL", () => {
  expect(findAgentPr(worker(1, { pr_number: 1, pr_folder: "/elsewhere", pr_url: "https://github.com/o/a/pull/1" }), prs, [])).toBe(prs[0]);
  expect(findAgentPr(worker(1, { pr_number: 2, pr_folder: "/b" }), prs, [])).toBe(prs[2]);
});

test("a conversation goes by the branch of its tree in that tree's repository, else by its recorded branch", () => {
  expect(findAgentPr(worker(1, { state: "talking", pr_number: 1, pr_folder: "/a", worktree: "/b-wt" }), prs, repos)).toBe(prs[2]);
  expect(findAgentPr(worker(1, { state: "talking", branch: "b1" }), prs, repos)).toBe(prs[0]);
  expect(findAgentPr(worker(1, { state: "talking" }), prs, repos)).toBeUndefined();
});

test("a conversation's branch is its pull request's, else its tree's; a queue worker has none", () => {
  expect(findAgentBranch(worker(1, { state: "talking", worktree: "/b-wt" }), prs, repos)).toBe("b2");
  expect(findAgentBranch(worker(1, { state: "talking", worktree: "/b-wt" }), [], repos)).toBe("b2");
  expect(findAgentBranch(worker(1, { state: "talking" }), prs, repos)).toBeUndefined();
  expect(findAgentBranch(worker(1, { pr_number: 2, pr_folder: "/b", worktree: "/b-wt" }), prs, repos)).toBeUndefined();
});

test("agents that wait, finish or have no listed pull request are left, in order", () => {
  const working = { agent_working: true };
  const ws = [worker(1, { branch: "b1", ...working }), worker(2, working), worker(3, { branch: "b1", ...working }), worker(4, { branch: "b1" }), worker(5, { branch: "b1", state: "checks" })];
  const { under, left } = placeAgents(ws, prs, []);
  expect(under.get("/a#1")!.map((w) => w.id)).toEqual([1, 3]);
  expect(left.map((w) => w.id)).toEqual([2, 4, 5]);
});

test("a pull request has a working agent only while a worker or conversation on it is mid-turn", () => {
  expect(hasWorkingAgent(prs[0], [worker(1, { branch: "b1", agent_working: true })], [])).toBe(true);
  expect(hasWorkingAgent(prs[2], [worker(1, { state: "talking", worktree: "/b-wt", agent_working: true })], repos)).toBe(true);
  expect(hasWorkingAgent(prs[0], [worker(1, { branch: "b1", agent_working: false })], [])).toBe(false);
  expect(hasWorkingAgent(prs[1], [worker(1, { branch: "b1", agent_working: true })], [])).toBe(false);
});
