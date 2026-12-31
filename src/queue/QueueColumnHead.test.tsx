import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, show, li, btn } from "./QueueColumn.helpers";

// --- the head ---

test("names the queue and adds an item from New item", () => {
  const { p, aside } = show();
  expect(aside.getAttribute("aria-label")).toBe("Queue of Harness");
  expect(aside.id).toBe("queue");
  expect(aside.className).toBe("queue");
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Queue");
  const add = btn("New item");
  expect(add.title).toMatch(/^Add an item to the project's queue\. \((⌘|Ctrl\+)N\)$/);
  fireEvent.click(add);
  expect(p.onNewItem).toHaveBeenCalledTimes(1);
});

test("New item shows its keyboard shortcut, hidden from its name, unless switched off", () => {
  const { rerender } = show();
  const hint = () => btn("New item").querySelector(".shortcut-hint");
  expect(hint()?.textContent).toMatch(/^(⌘|Ctrl\+)N$/);
  expect(hint()?.getAttribute("aria-hidden")).toBe("true");
  rerender({ showShortcut: false });
  expect(hint()).toBeNull();
});

test("a wide desktop shows the list, with no view buttons and nothing saved", () => {
  const { aside } = show();
  expect(aside.className).toBe("queue");
  expect(screen.queryByRole("button", { name: "List view" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Grid view" })).toBeNull();
  expect(localStorage.getItem("queueView")).toBeNull();
});

test("the phone shows the grid", () => {
  expect(show({ phone: true }).aside.className).toBe("queue grid");
});

test("a narrow queue shows the grid, and a narrower one in one column; widening returns to the list", () => {
  const { aside, rerender } = show({ width: 379 });
  expect(aside.className).toBe("queue grid fit");
  rerender({ width: 259 });
  expect(aside.className).toBe("queue grid fit one-col");
  rerender({ width: 260 });
  expect(aside.className).toBe("queue grid fit");
  rerender({ width: 380 });
  expect(aside.className).toBe("queue");
});

test("pauses a running queue", () => {
  const { p } = show();
  const b = btn("Pause the queue");
  expect(b.title).toBe("Pause the queue");
  expect(b.getAttribute("aria-pressed")).toBe("false");
  expect(b.querySelector("svg")).toBeTruthy();
  fireEvent.click(b);
  expect(p.call).toHaveBeenCalledWith("set_queue_paused", { project: "proj", on: true });
  expect(screen.queryByText(/^Paused: /)).toBeNull();
});

test("a Clarify item in the unread set shows the blue dot, a queued one without it does not", () => {
  show({ items: [item({ id: 71, state: "clarify" }), item({ id: 72 })], unread: new Set(["q\n71"]) });
  expect(li(71).querySelector(".dot.unread")).toBeTruthy();
  expect(li(72).querySelector(".dot.unread")).toBeNull();
});

test("resumes a paused queue and says nothing new starts, not who it waits for", () => {
  const { p } = show({ paused: true, ahead: { waits: ["Other", 2] } });
  const b = btn("Resume the queue");
  expect(b.title).toBe("Resume the queue");
  expect(b.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(b);
  expect(p.call).toHaveBeenCalledWith("set_queue_paused", { project: "proj", on: false });
  expect(screen.getByText("Paused: no new item starts. Items already working carry on.").className).toBe("muted queue-ahead");
  expect(screen.queryByText(/Waiting for Other/)).toBeNull();
});

test("says which project it waits for and how many items are ahead", () => {
  const { rerender } = show({ ahead: { waits: ["Other", 2] } });
  expect(screen.getByText("Waiting for Other: 2 items ahead").className).toBe("muted queue-ahead");
  rerender({ ahead: { waits: ["Other", 1] } });
  expect(screen.getByText("Waiting for Other: 1 item ahead")).toBeTruthy();
  rerender({ ahead: null });
  expect(screen.queryByText(/Waiting for/)).toBeNull();
});

test("says a project below the agent work line starts no item, unless it is paused", () => {
  const { rerender } = show({ ahead: "below_line" });
  expect(screen.getByText("Below the agent work line: no new item starts.").className).toBe("muted queue-ahead");
  expect(screen.queryByText(/Waiting for/)).toBeNull();
  rerender({ ahead: "below_line", paused: true });
  expect(screen.queryByText(/agent work line/)).toBeNull();
});

test("shows the error as an alert", () => {
  const { rerender } = show({ error: "It broke" });
  const alert = screen.getByRole("alert");
  expect(alert.textContent).toBe("It broke");
  expect(alert.className).toBe("error");
  rerender({ error: null });
  expect(screen.queryByRole("alert")).toBeNull();
});

test("the queue can take the focus from a script but is not in the tab order", () => {
  const { aside } = show();
  expect(aside.getAttribute("tabindex")).toBe("-1");
});
