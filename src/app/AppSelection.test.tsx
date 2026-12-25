import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { followView } from "../chat";
import { project, session, item, serve, select, stored, countOf, settle, restored, listed } from "./App.helpers";

// The selection saved by the last run, as App reads it at start and writes it back at once.
test.each([
  ["nothing saved", null, { project: null, view: null, brief: null }],
  ["unreadable JSON", "{", { project: null, view: null, brief: null }],
  ["a project id that is not text", JSON.stringify({ project: 7, view: null }), { project: null, view: null, brief: null }],
  ["a session view", JSON.stringify({ project: "p1", view: { session: "b1" } }), { project: "p1", view: { session: "b1" }, brief: null }],
  ["a session id that is not text", JSON.stringify({ project: "p1", view: { session: 3 } }), { project: "p1", view: null, brief: null }],
  ["a pull request with its folder", JSON.stringify({ project: "p1", view: { session: "project", pr: 5, cwd: "/p1" } }), { project: "p1", view: { session: "project", pr: 5, cwd: "/p1" }, brief: null }],
  ["a pull request without its folder", JSON.stringify({ project: "p1", view: { session: "project", pr: 5 } }), { project: "p1", view: null, brief: null }],
  ["a file without its folder", JSON.stringify({ project: "p1", view: { session: "project", file: "a.md" } }), { project: "p1", view: null, brief: null }],
  ["a file with a folder that is not text", JSON.stringify({ project: "p1", view: { session: "project", file: "a.md", cwd: 1 } }), { project: "p1", view: null, brief: null }],
  ["an open queue item", JSON.stringify({ project: "p1", view: null, brief: 12 }), { project: "p1", view: null, brief: 12 }],
  ["a queue item id that is not a whole number", JSON.stringify({ project: "p1", view: null, brief: "12" }), { project: "p1", view: null, brief: null }],
])("a saved selection with %s starts as read", async (_, saved, expected) => {
  serve({ projects: [project("p1", "Alpha")] });
  if (saved !== null) localStorage.setItem("selection", saved);
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(stored()).toEqual(expected));
});

test("a project's saved view on the back end opens at start when it is valid", async () => {
  serve({ projects: [project("p1", "Alpha")], state: { view: { session: "b9" } } });
  select("p1");
  render(<App />);
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: { session: "b9" }, brief: null }));
});

test("a project's saved view on the back end without its folder is dropped", async () => {
  serve({ projects: [project("p1", "Alpha")], state: { view: { session: "project", pr: 4 } } });
  select("p1");
  render(<App />);
  await waitFor(() => expect(restored("p1")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: null, brief: null });
});

// After a restart the project and view this window last showed open again, whatever another device saved on the back
// end since (a phone opens the unread item a tapped notification names) and whatever is unread.
test("a saved view opens at start over the back end's view of another device and an unread session", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1", "b9"] })],
    sessions: [session("b1"), session("b9")],
    seen: { "s\nb9": 0 },
    state: { view: { session: "b9" } },
  });
  select("p1", { session: "b1" });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: { session: "b1" }, brief: null });
});

test("a queue item open before a restart opens again at start", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(12, "p1", { state: "queued", agent_working: false, description: "The saved item" }), item(5, "p2", { state: "clarify", agent_working: false })],
    listed: true,
    seen: { "q\n5": 1 },
    state: { view: { session: "b9" } },
  });
  localStorage.setItem("selection", JSON.stringify({ project: "p1", view: null, brief: 12 }));
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  await screen.findByRole("heading", { level: 2, name: "The saved item" });
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  await act(async () => {});
  expect(stored()).toEqual({ project: "p1", view: null, brief: 12 });
});

test("a project's view on the back end that loads after another project opened is dropped", async () => {
  let load: (state: unknown) => void = () => {};
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], state: new Promise((r) => (load = r)) as never });
  select("p1");
  render(<App />);
  await waitFor(() => expect(restored("p1")).toBe(true));
  // A chat's view of a project the window has not listed yet opens nothing.
  await waitFor(() => expect(listed("Beta")).toBe(true));
  act(() => followView({ kind: "project", key: "p2" }));
  await act(async () => load({ view: { session: "b9" } }));
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("opening a queue item saves it with the selection", async () => {
  serve({ projects: [project("p1", "Alpha")], queue: [item(12, "p1", { state: "queued", agent_working: false })], listed: true });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  fireEvent.click(await screen.findByText("item 12"));
  await waitFor(() => expect(stored()).toEqual({ project: "p1", view: null, brief: 12 }));
});
