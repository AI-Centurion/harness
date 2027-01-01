import { expect, test, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { playChime, setChimesOn } from "./useChimes";
import { project, session, item, serve, select, countOf, settle } from "./App.helpers";

test("a project with nothing waiting shows no count", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "list_all_queue")).toBe(true));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "git_repo")).toBe(true));
  expect(countOf("Alpha")).toBeNull();
});

test("the sound switch saved off silences the chime once the app has loaded its settings", async () => {
  const context = vi.fn();
  vi.stubGlobal("AudioContext", context);
  setChimesOn(true);
  serve({ projects: [project("p1", "Alpha")], settings: { relevant_prs_only: true, personas: { personas: [] }, chimes: false } });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_settings")).toBe(true));
  await act(async () => {});
  await playChime(1);
  expect(context).not.toHaveBeenCalled();
  setChimesOn(true);
});

test("a linked session asking the user counts once as a question; one that only works does not", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1", "b2"] })],
    sessions: [session("b1", { asking: true }), session("b2", { working: true })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false }));
});

test("a session of a project it is not linked to does not count", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: [] }), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  expect(countOf("Alpha")).toBeNull();
});

test("a queue worker asking the user counts as a question for its own project only", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true }), item(8, "p1", { agent_asking: false })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")).toEqual({ label: "1 thing waiting for you: 1 question", text: "1", blocked: false }));
  expect(countOf("Beta")).toBeNull();
});

test("a worker whose session is also a linked row counts once, as the worker", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, sessionId: "shared" })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: "shared" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("1 thing waiting for you: 1 question"));
});

test("a worker with no session id does not hide a linked row whose session id is also missing", async () => {
  serve({
    projects: [project("p1", "Alpha", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true, sessionId: null })],
    queue: [item(7, "p1", { agent_asking: true, worker_session_id: null })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("2 things waiting for you: 2 questions"));
});

test("an item with questions for the user counts, unless its questions conversation already asks", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [
      item(3, "p1", { state: "clarify", agent_working: false }),
      item(4, "p1", { state: "clarify", agent_working: false }),
      item(5, "p2", { state: "clarify", agent_working: false }),
      item(9, "p1", { state: "talking", agent_asking: true, parent_id: 4, spawn_kind: "clarify" }),
    ],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("2 things waiting for you: 2 questions (1 in the queue's Clarify)"));
  expect(countOf("Beta")?.label).toBe("1 thing waiting for you: 1 question (it is in the queue's Clarify)");
});

test("an item with questions still counts while its questions conversation starts", async () => {
  serve({
    projects: [project("p1", "Alpha")],
    queue: [item(3, "p1", { state: "clarify", agent_working: false }), item(9, "p1", { state: "talking", agent_asking: false, parent_id: 3, spawn_kind: "clarify" })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("1 thing waiting for you: 1 question (it is in the queue's Clarify)"));
});

test("an asking conversation about another item, or not about questions, leaves the item counted", async () => {
  serve({
    projects: [project("p1", "Alpha")],
    queue: [
      item(3, "p1", { state: "clarify", agent_working: false }),
      item(9, "p1", { state: "talking", agent_asking: true, parent_id: 3, spawn_kind: "chat" }),
      item(10, "p1", { state: "talking", agent_asking: true, parent_id: 99, spawn_kind: "clarify" }),
    ],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(countOf("Alpha")?.label).toBe("3 things waiting for you: 3 questions (1 in the queue's Clarify)"));
});

test("the buttons that bring the sidebar back show the red count of every project added up", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(7, "p1", { agent_asking: true }), item(8, "p2", { agent_asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(screen.getAllByRole("button", { name: "Show sidebar, 2 waiting" }).length).toBeGreaterThan(0));
  for (const button of screen.getAllByRole("button", { name: "Show sidebar, 2 waiting" })) expect(button.querySelector(".waiting")!.textContent).toBe("2");
  expect(screen.getByRole("button", { name: "Projects and sessions, 2 waiting" }).querySelector(".waiting")!.textContent).toBe("2");
});

test("the buttons that bring the sidebar back show no count while nothing waits", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  select("p1");
  render(<App />);
  await settle("Alpha", () => expect(screen.getAllByRole("button", { name: "Show sidebar" }).length).toBeGreaterThan(0));
  for (const button of screen.getAllByRole("button", { name: "Show sidebar" })) expect(button.querySelector(".waiting")).toBeNull();
  expect(screen.getByRole("button", { name: "Projects and sessions" }).querySelector(".waiting")).toBeNull();
});
