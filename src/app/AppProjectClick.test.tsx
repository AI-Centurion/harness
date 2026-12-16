import { expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { project, session, pr, item, serve, select, stored, countOf, settle, click, restored } from "./App.helpers";

test("a click on a project with one question opens the session that asks", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1", { asking: true })],
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one pull request ready opens that pull request", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(5)] } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 5, cwd: "/p2" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one item with questions opens its brief", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(5, "p2", { state: "clarify", agent_working: false })], seen: { "q\n5": 1 } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 5 }));
  expect(restored("p2")).toBe(false);
});

test("a selected item with questions and no conversation starts one", async () => {
  const talk = item(9, "p2", { state: "talking", parent_id: 5, spawn_kind: "clarify" });
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(5, "p2", { state: "clarify", agent_working: false })], listed: true, clarifyTalk: talk, seen: { "q\n5": 1 } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_clarify", { id: 5 }));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_clarify")).toHaveLength(1);
});

test("a selected item with questions shows its conversation, not its brief", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(5, "p2", { state: "clarify", agent_working: false }), item(9, "p2", { state: "talking", parent_id: 5, spawn_kind: "clarify", worker_session_id: "s9", worker_pane: "%9" })],
    listed: true,
    seen: { "q\n5": 1 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  click("Beta");
  await waitFor(() => expect(document.querySelector(".pane")).not.toBeNull());
  expect(screen.queryByRole("heading", { name: "Questions for you" })).toBeNull();
  expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "open_clarify")).toBe(false);
});

test("a click on a project with two things waiting restores its last view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], swept: { "/p2": [pr(5), pr(6)] } });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("2"));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("a click on a project with nothing waiting restores its last view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")] });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
});
