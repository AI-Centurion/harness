import { expect, test } from "vitest";
import { worker, pr } from "./SessionPanel.helpers";
import { listLooseTrees, placeWork } from "./workRows";

const prs = [{ ...pr(1), cwd: "/a" }];
const repo = { cwd: "/a", worktrees: [{ path: "/a", branch: "main" }, { path: "/a-wt", branch: "b1" }], branches: [] };

test("a worker goes under its pull request whether it works or waits; the rest are loose, and conversations come apart", () => {
  const ws = [worker(1, { branch: "b1", agent_working: true }), worker(2, { branch: "b1", state: "checks" }), worker(3), worker(4, { state: "talking", branch: "b1" })];
  const { under, loose, talks } = placeWork(ws, prs, []);
  expect(under.get("/a#1")!.map((w) => w.id)).toEqual([1, 2]);
  expect(loose.map((w) => w.id)).toEqual([3]);
  expect(talks.map((w) => w.id)).toEqual([4]);
});

test("a tree is loose when no running agent holds it", () => {
  const held = worker(1, { worktree: "/a-wt" });
  expect(listLooseTrees([repo], [held], [held]).map((t) => t.path)).toEqual(["/a"]);
  expect(listLooseTrees([repo], [held], []).map((t) => t.path)).toEqual(["/a", "/a-wt"]);
});
