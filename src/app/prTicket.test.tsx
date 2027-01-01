import { expect, test } from "vitest";
import { makeItem, makePr, makeProject } from "../mock/fixtures";
import { prTicket } from "./prTicket";
import type { Swept } from "./usePrSweep";

const project = makeProject("p", "p", { project_contexts: [{ path: "/repo", tmux_session: null }] });
const pr = makePr(1038, { headRefName: "auto-answer", url: "https://github.com/o/r/pull/1038" });
const swept: Swept = { "/repo": { prs: [pr], worktrees: [], github: "o/r", at: 1 } };
const view = { session: "project", pr: 1038, cwd: "/repo" };

test("the item on the shown pull request's branch is its ticket, as for one a GitHub run just opened", () => {
  const items = [makeItem({ id: 1, project_id: "p" }), makeItem({ id: 2054, project_id: "p", branch: "auto-answer" })];
  expect(prTicket(view, project, items, swept)).toBe(2054);
});

test("an item that recorded the pull request is its ticket, also when no list holds the pull request yet", () => {
  const items = [makeItem({ id: 7, project_id: "p", pr_number: 1038, pr_folder: "/repo" })];
  expect(prTicket(view, project, items, {})).toBe(7);
});

test("the same number in another repository, no pull request shown, or no item on it gives no ticket", () => {
  const other = makeItem({ id: 8, project_id: "p", pr_number: 1038, pr_url: "https://github.com/o/other/pull/1038" });
  expect(prTicket(view, project, [other], swept)).toBeNull();
  expect(prTicket({ session: "project" }, project, [makeItem({ id: 2, project_id: "p", branch: "auto-answer" })], swept)).toBeNull();
  expect(prTicket(view, project, [makeItem({ id: 3, project_id: "p" })], swept)).toBeNull();
});

test("an item that moved on from the pull request's branch is its ticket only when no item is on it now", () => {
  const moved = makeItem({ id: 4, project_id: "p", branch: "next", earlier_branches: ["auto-answer"] });
  expect(prTicket(view, project, [moved], swept)).toBe(4);
  expect(prTicket(view, project, [moved, makeItem({ id: 5, project_id: "p", branch: "auto-answer" })], swept)).toBe(5);
});

test("a ticket done in its lead's pull request leaves the lead as the pull request's ticket", () => {
  const nested = makeItem({ id: 9, project_id: "p", pr_number: 1038, pr_folder: "/repo", lead_id: 10 });
  const lead = makeItem({ id: 10, project_id: "p", pr_number: 1038, pr_folder: "/repo", branch: "auto-answer" });
  expect(prTicket(view, project, [nested, lead], swept)).toBe(10);
});
