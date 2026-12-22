import { expect, test } from "vitest";
import { worker, pr } from "./SessionPanel.helpers";
import { placeWork } from "./workRows";

const prs = [{ ...pr(1), cwd: "/a" }];

test("an agent goes under its pull request whether it works or waits, a conversation too; the rest are loose, conversations apart", () => {
  const ws = [
    worker(1, { branch: "b1", agent_working: true }),
    worker(2, { branch: "b1", state: "checks" }),
    worker(3),
    worker(4, { state: "talking", branch: "b1" }),
    worker(5, { state: "talking", branch: "other" }),
  ];
  const { under, loose, talks } = placeWork(ws, prs, []);
  expect(under.get("/a#1")!.map((w) => w.id)).toEqual([1, 2, 4]);
  expect(loose.map((w) => w.id)).toEqual([3]);
  expect(talks.map((w) => w.id)).toEqual([5]);
});

test("a conversation goes under the pull request of the branch its working tree has checked out", () => {
  const repos = [{ cwd: "/a", worktrees: [{ path: "/wt-1", branch: "b1" }], branches: [] }];
  const { under, talks } = placeWork([worker(4, { state: "talking", worktree: "/wt-1" })], prs, repos);
  expect(under.get("/a#1")!.map((w) => w.id)).toEqual([4]);
  expect(talks).toEqual([]);
});
