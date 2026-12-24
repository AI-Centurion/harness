import { expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { project, session, pr, item, Backend, serve, select, stored, countOf, settle, click, restored } from "./App.helpers";

// Blue: something that changed since the user last saw it. A session not working has rank 1; seen at 0, it is blue.
test("a click on a project with one changed session and nothing red opens that session", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "b1" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with one changed queue worker and nothing red opens its brief", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta")],
    queue: [item(12, "p2", { agent_working: false, worker_pane: "%3", state: "working" })],
    seen: { "w\n12": 0, "q\n12": 99 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "list_all_queue")).toBe(true));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(stored()?.project).toBe("p2"));
  expect(stored()).toEqual({ project: "p2", view: null, brief: 12 });
  expect(restored("p2")).toBe(false);
});

// A queue worker that replied and then started working again, before anyone opened it.
test("a worker's blue dot stays when it starts working again, and goes when the worker is opened", async () => {
  const backend: Backend = {
    projects: [project("p1", "Alpha")],
    queue: [item(12, "p1", { agent_working: false, worker_pane: "%3", state: "working" })],
    listed: true,
    seen: { "w\n12": 0, "q\n12": 0 },
    more: { save_seen: () => null, save_collapsed_groups: () => null },
  };
  serve(backend);
  select("p1");
  render(<App />);
  // The group's heading; its dot shows only while the group is shut.
  const agents = () => screen.getByRole("button", { name: /^Agents/ });
  const row = () => document.querySelector(".agent-row")!;
  await waitFor(() => expect(row()?.querySelector(".dot.unread")).toBeTruthy());
  backend.queue = [item(12, "p1", { agent_working: true, worker_pane: "%3", state: "working" })];
  await waitFor(() => expect(row().querySelector(".spinner")).toBeTruthy(), { timeout: 4000 });
  expect(row().querySelector(".dot.unread")).toBeTruthy();
  fireEvent.click(agents());
  await waitFor(() => expect(agents().getAttribute("aria-label")).toBe("Agents, 1 hidden, something here changed"));
  fireEvent.click(agents());
  await waitFor(() => expect(row()).toBeTruthy());
  fireEvent.click(within(row() as HTMLElement).getByText("item 12"));
  await waitFor(() => expect(row().querySelector(".dot.unread")).toBeNull());
  fireEvent.click(agents());
  await waitFor(() => expect(agents().getAttribute("aria-label")).toBe("Agents, 1 hidden"));
  fireEvent.click(agents());
  await waitFor(() => expect(row()).toBeTruthy());
});

test("a click on a project with one thing red and one blue opens the red one", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    swept: { "/p2": [pr(5)] },
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("1"));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 5, cwd: "/p2" }, brief: null }));
  expect(restored("p2")).toBe(false);
});

test("a click on a project with two things red and one blue restores its last view", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1"] })],
    sessions: [session("b1")],
    swept: { "/p2": [pr(5), pr(6)] },
    seen: { "s\nb1": 0 },
  });
  select("p1");
  render(<App />);
  await settle("Beta", () => expect(countOf("Beta")?.text).toBe("2"));
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
  expect(stored()).toEqual({ project: "p2", view: null, brief: null });
});

test("a click on a project with two changed sessions restores its last view", async () => {
  serve({
    projects: [project("p1", "Alpha"), project("p2", "Beta", { session_ids: ["b1", "b2"] })],
    sessions: [session("b1"), session("b2")],
    seen: { "s\nb1": 0, "s\nb2": 0 },
  });
  select("p1");
  render(<App />);
  await screen.findAllByText("Beta");
  await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "get_seen")).toBe(true));
  click("Beta");
  await waitFor(() => expect(restored("p2")).toBe(true));
});

// A Review item whose rank fell while unread is saved as unopened: blue until it is opened. Its pull request, which a
// click on a read Review row opens, does not mark it read, so a click on the unread row opens its ticket instead.
test("a click on an unread Review row opens its ticket and clears its blue dot for good; then it opens the pull request", async () => {
  const backend: Backend = {
    projects: [project("p1", "Alpha")],
    queue: [item(12, "p1", { state: "review", agent_working: false, pr_number: 101, pr_folder: "/p1" })],
    listed: true,
    seen: { "q\n12": -1 },
    more: { save_seen: ({ changed }) => void Object.assign(backend.seen!, changed) },
  };
  serve(backend);
  select("p1");
  render(<App />);
  const row = () => document.querySelector('li[data-id="12"]') as HTMLElement;
  await waitFor(() => expect(row()?.querySelector(".dot.unread")).toBeTruthy());
  expect(row().querySelector("[data-target]")!.textContent).toBe("Ticket");
  fireEvent.click(row());
  await waitFor(() => expect(stored()?.brief).toBe(12));
  await waitFor(() => expect(row().querySelector(".dot.unread")).toBeNull());
  expect(backend.seen).toEqual({ "q\n12": 0 });
  expect(row().querySelector("[data-target]")!.textContent).toBe("PR #101");
  // Past the next read of the seen ranks, with the pull request open in place of the ticket. jsdom has no
  // scrollIntoView, which brings the pull request's ticket into view.
  Element.prototype.scrollIntoView = vi.fn();
  try {
    fireEvent.click(row());
    await new Promise((r) => setTimeout(r, 5500));
    expect(stored()?.view).toEqual({ session: "project", pr: 101, cwd: "/p1" });
    expect(row().querySelector(".dot.unread")).toBeNull();
    expect(row().classList).toContain("open");
  } finally {
    delete (Element.prototype as Partial<Element>).scrollIntoView;
  }
}, 10000);
