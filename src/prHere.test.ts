// Which project lists a pull request whose repository several projects hold.
import { expect, test } from "vitest";
import { makeItem, makePr, makeProject } from "./mock/fixtures";
import { makePrHere, type RepoOf } from "./prHere";
import type { QueueItem } from "./util";

const holding = (id: string, ...paths: string[]) => makeProject(id, id, { project_contexts: paths.map((path) => ({ path, tmux_session: null })) });
// a and b share one folder; d holds its own clone of the same repository; c holds neither.
const projects = [holding("a", "/shared"), holding("b", "/shared"), holding("c", "/elsewhere"), holding("d", "/clone")];
const repos: Record<string, string> = { "/shared": "o/r", "/clone": "o/r", "/elsewhere": "o/other" };
const pr = makePr(1, { headRefName: "fix", url: "https://github.com/O/R/pull/1" });
const listedIn = (items: QueueItem[], cwd = "/shared", repoOf: RepoOf = (f) => repos[f], shown = pr) => {
  const here = makePrHere(projects, items, repoOf);
  return ["a", "b", "c", "d"].filter((p) => here(p, cwd, shown));
};

test("with no queue item or conversation on it, every project lists it", () => {
  expect(listedIn([])).toEqual(["a", "b", "c", "d"]);
  expect(listedIn([], "/clone")).toEqual(["a", "b", "c", "d"]);
});

test("a queue item on its branch keeps it to the item's project", () => {
  expect(listedIn([makeItem({ project_id: "b", branch: "fix" })])).toEqual(["b"]);
});

test("a queue item that recorded it keeps it to the item's project", () => {
  expect(listedIn([makeItem({ project_id: "a", pr_folder: "/shared", pr_number: 1 })])).toEqual(["a"]);
});

test("queue items in two projects list it in both", () => {
  expect(listedIn([makeItem({ id: 1, project_id: "a", branch: "fix" }), makeItem({ id: 2, project_id: "b", branch: "fix" })])).toEqual(["a", "b"]);
});

test("a claim in one clone of the repository hides it in a project with another clone", () => {
  expect(listedIn([makeItem({ project_id: "d", branch: "fix" })])).toEqual(["d"]);
  expect(listedIn([makeItem({ project_id: "d", pr_folder: "/clone", pr_number: 1 })])).toEqual(["d"]);
  expect(listedIn([makeItem({ project_id: "a", branch: "fix" })], "/clone")).toEqual(["a"]);
});

test("a recorded pull request URL places it when the recorded folder's repository is not known", () => {
  const item = makeItem({ project_id: "d", pr_folder: "/gone", pr_number: 1, pr_url: "https://github.com/o/r/pull/1" });
  expect(listedIn([item])).toEqual(["d"]);
});

test("without known repositories, folders are compared by path", () => {
  expect(listedIn([makeItem({ project_id: "d", branch: "fix" })], "/shared", () => undefined)).toEqual(["a", "b", "c", "d"]);
  expect(listedIn([makeItem({ project_id: "a", branch: "fix" })], "/shared", () => undefined)).toEqual(["a"]);
});

test("a conversation on its branch, or that recorded it, claims it", () => {
  expect(listedIn([makeItem({ project_id: "d", state: "talking", kind: "conversation", branch: "fix" })])).toEqual(["d"]);
  expect(listedIn([makeItem({ project_id: "b", state: "talking", kind: "conversation", pr_folder: "/shared", pr_number: 1 })])).toEqual(["b"]);
});

test("an item whose project holds no clone of the repository, or with another number, does not claim it", () => {
  const items = [
    makeItem({ id: 1, project_id: "c", branch: "fix" }),
    makeItem({ id: 2, project_id: "gone", branch: "fix" }),
    makeItem({ id: 3, project_id: "b", pr_folder: "/shared", pr_number: 2 }),
    makeItem({ id: 4, project_id: "b", pr_folder: "/elsewhere", pr_number: 1 }),
    makeItem({ id: 5, project_id: "b", pr_folder: "/gone", pr_number: 1, pr_url: "https://github.com/o/other/pull/1" }),
  ];
  expect(listedIn(items)).toEqual(["a", "b", "c", "d"]);
});

test("a conversation that moved to another branch keeps both pull requests in its own project, from either clone", () => {
  const conversation = makeItem({ project_id: "d", state: "talking", kind: "conversation", branch: "next", earlier_branches: ["fix"] });
  const next = makePr(2, { headRefName: "next", url: "https://github.com/O/R/pull/2" });
  for (const cwd of ["/shared", "/clone"]) {
    expect(listedIn([conversation], cwd)).toEqual(["d"]);
    expect(listedIn([conversation], cwd, undefined, next)).toEqual(["d"]);
  }
});
