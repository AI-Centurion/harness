import { expect, test } from "vitest";
import { worker, pr } from "./SessionPanel.helpers";
import { placeWork } from "./workRows";

const prs = [{ ...pr(1), cwd: "/a" }];

test("a worker goes under its pull request whether it works or waits; the rest are loose, and conversations come apart", () => {
  const ws = [worker(1, { branch: "b1", agent_working: true }), worker(2, { branch: "b1", state: "checks" }), worker(3), worker(4, { state: "talking", branch: "b1" })];
  const { under, loose, talks } = placeWork(ws, prs, []);
  expect(under.get("/a#1")!.map((w) => w.id)).toEqual([1, 2]);
  expect(loose.map((w) => w.id)).toEqual([3]);
  expect(talks.map((w) => w.id)).toEqual([4]);
});
