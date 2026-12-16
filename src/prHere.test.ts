// Which project lists a pull request whose folder several projects share.
import { expect, test } from "vitest";
import { makeItem, makePr, makeProject } from "./mock/fixtures";
import { makePrHere } from "./prHere";

const shared = (id: string) => makeProject(id, id, { project_contexts: [{ path: "/shared", tmux_session: null }] });
const projects = [shared("a"), shared("b"), makeProject("c", "c")];
const pr = makePr(1, { headRefName: "fix" });
const listedIn = (items: Parameters<typeof makePrHere>[1]) => {
  const here = makePrHere(projects, items);
  return ["a", "b", "c"].filter((p) => here(p, "/shared", pr));
};

test("with no queue item on it, every project lists it", () => {
  expect(listedIn([])).toEqual(["a", "b", "c"]);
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

test("an item whose project does not hold the folder, a conversation, or another number does not claim it", () => {
  const items = [
    makeItem({ id: 1, project_id: "c", branch: "fix" }),
    makeItem({ id: 2, project_id: "gone", branch: "fix" }),
    makeItem({ id: 3, project_id: "a", branch: "fix", state: "talking" }),
    makeItem({ id: 4, project_id: "b", pr_folder: "/shared", pr_number: 2 }),
    makeItem({ id: 5, project_id: "b", pr_folder: "/other", pr_number: 1 }),
  ];
  expect(listedIn(items)).toEqual(["a", "b", "c"]);
});
