import { beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { project, serve, select, stored, THREE } from "./App.helpers";

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

// Both modifiers, so the test holds on a Mac (Cmd) and elsewhere (Ctrl).
const press = (key: string, shiftKey = true) => fireEvent.keyDown(document.body, { key, metaKey: true, ctrlKey: true, shiftKey });
const harnessDialog = () => screen.queryByText(/^New item for Harness/);
const withHarness = (path: string, archived = false) => [THREE[0], project("p2", "Harness", { archived, project_contexts: [{ path, tmux_session: null }] })];
const adds = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "add_queue_item").map(([, a]) => a);

test("Cmd/Ctrl+Shift+F adds an item to the Harness project and leaves the open project selected", async () => {
  select("p1");
  serve({ projects: withHarness("/Users/me/harness"), more: { add_queue_item: () => 7 } });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(stored().project).toBe("p1"));
  press("f");
  expect(harnessDialog()).not.toBeNull();
  // Cmd+N cannot open a second dialog over it.
  press("n", false);
  expect(screen.getAllByRole("dialog", { hidden: true }).filter((d) => (d as HTMLDialogElement).open && d.textContent?.startsWith("New item"))).toHaveLength(1);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Fix it" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(adds()).toEqual([{ project: "p2", text: "Fix it", images: [] }]));
  await waitFor(() => expect(harnessDialog()).toBeNull());
  expect(stored().project).toBe("p1");
});

test("it works with no project selected, and with the Harness project selected", async () => {
  serve({ projects: withHarness("/Users/me/harness-harness/"), more: { add_queue_item: () => 7 } });
  render(<App />);
  await screen.findAllByText("Alpha");
  press("f");
  expect(harnessDialog()).not.toBeNull();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "One" } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
  await waitFor(() => expect(adds()).toHaveLength(1));
});

test("it does nothing without an unarchived project whose folder is named harness", async () => {
  for (const projects of [THREE, withHarness("/Users/me/harness", true), withHarness("/Users/me/notharness")]) {
    serve({ projects });
    const { unmount } = render(<App />);
    await screen.findAllByText("Alpha");
    press("f");
    expect(document.querySelector("dialog.new-item")).toBeNull();
    unmount();
  }
});
