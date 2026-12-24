import { expect, test } from "vitest";
import { makeItem, makeProject } from "../mock/fixtures";
import { shownTicket } from "./shownTicket";

const project = makeProject("p", "p", { project_contexts: [{ path: "/repo", tmux_session: null }] });
const ticket = makeItem({ id: 7, project_id: "p", state: "clarify", pr_number: 5, pr_folder: "/repo" });
const questions = makeItem({ id: 8, project_id: "p", state: "talking", parent_id: 7, spawn_kind: "clarify" });
const chat = makeItem({ id: 9, project_id: "p", state: "talking" });
const shown = (over: Partial<Parameters<typeof shownTicket>[0]>) =>
  shownTicket({ briefId: null, archivedItem: null, workers: [questions, chat], view: null, project, items: [ticket], swept: {}, ...over });

test("an opened ticket, and the conversation about its questions, show that ticket", () => {
  expect(shown({ briefId: 7 })).toBe(7);
  expect(shown({ briefId: 8 })).toBe(7);
});

test("a conversation without a ticket shows none, nor does a ticket whose queue has not loaded", () => {
  expect(shown({ briefId: 9 })).toBeNull();
  expect(shown({ briefId: 8, items: [] })).toBeNull();
});

test("a pull request shows its ticket, unless an archived ticket or an opened item takes the pane", () => {
  const view = { session: "project", pr: 5, cwd: "/repo" };
  expect(shown({ view })).toBe(7);
  expect(shown({ view, briefId: 9 })).toBeNull();
  expect(shown({ view, archivedItem: { item: ticket } as Parameters<typeof shownTicket>[0]["archivedItem"] })).toBeNull();
});
