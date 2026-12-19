import { expect, test, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { openAgent } from "../util";
import { item, project, serve, select, stored } from "./App.helpers";

test("an agent link opens the item's conversation in its project, not its brief", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], queue: [item(9, "p2", { state: "talking", worker_session_id: "s9", worker_pane: "%9" })], listed: true });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(screen.getAllByText("Beta").length).toBeGreaterThan(0));
  act(() => openAgent(9, "p1"));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 9 }));
  await waitFor(() => expect(document.querySelector(".pane")).not.toBeNull());
});

test("an agent link to an item the queue has not listed yet opens the project it names", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")] });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  act(() => openAgent(9, "p2"));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: null, brief: 9 }));
});

test("the hidden System project is not in the sidebar, yet an agent link opens its conversation", async () => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  serve({ projects: [project("p1", "Alpha"), project("system", "System", { hidden: true })], queue: [item(9, "system", { state: "talking", worker_session_id: "s9", worker_pane: "%9" })], listed: true });
  select("p1");
  render(<App />);
  await screen.findAllByText("Alpha");
  expect(screen.queryByText("System")).toBeNull();
  act(() => openAgent(9, "p1"));
  await waitFor(() => expect(stored()).toEqual({ project: "system", view: null, brief: 9 }));
  await waitFor(() => expect(document.querySelector(".pane")).not.toBeNull());
});
