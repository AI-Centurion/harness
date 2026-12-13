import { expect, test } from "vitest";
import { makeItem, makePr, makeProject, makeSession } from "./fixtures";

test("each builder fills the defaults and takes the fields given", () => {
  expect(makeProject("p", "P")).toMatchObject({ id: "p", name: "P", archived: false, project_contexts: [{ path: "/p", tmux_session: null }] });
  expect(makeProject("p", "P", { archived: true }).archived).toBe(true);
  expect(makeSession("b")).toMatchObject({ bridgeSessionId: "b", cwd: "/cwd-b", sessionId: "sid-b" });
  expect(makeSession("b", { working: true }).working).toBe(true);
  expect(makeItem()).toMatchObject({ id: 7, project_id: "p", state: "queued", text: "Do the thing\nmore" });
  expect(makeItem({ id: 9 }).id).toBe(9);
  expect(makePr(3)).toMatchObject({ number: 3, title: "PR 3", headRefName: "branch-3", url: "https://github.com/o/r/pull/3" });
  expect(makePr(3, { readyToMerge: false }).readyToMerge).toBe(false);
});
