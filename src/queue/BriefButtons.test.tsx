import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, project, btn, brief, buttons } from "./queue.helpers";

test("a queued item's buttons, in order", async () => {
  await brief();
  expect(buttons().map((b) => b.textContent)).toEqual(["Request changes", "Overnight", "Pause", "Do it now", "Chat", "Archive", "Delete"]);
  expect(btn("Request changes").className).toBe("primary");
  expect(btn("Delete").className).toBe("close");
});

test("Request changes holds a queued item", async () => {
  const { p } = await brief();
  fireEvent.click(btn("Request changes"));
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenLastCalledWith("hold_queue_item", { id: 7 });
});

test("an item waiting on its checks is marked done or failed, or sent back to the queue", async () => {
  const { p } = await brief({ item: item({ state: "checks" }) });
  expect(buttons().map((b) => b.textContent)).toEqual(["Mark done", "Mark failed", "Back to queue", "Chat", "Archive", "Delete"]);
  for (const [name, to] of [["Mark done", "done"], ["Mark failed", "failed"], ["Back to queue", "queued"]]) {
    fireEvent.click(btn(name));
    expect(p.call).toHaveBeenLastCalledWith("leave_checks", { id: 7, to });
  }
});

test("Overnight and Pause toggle the item", async () => {
  const { p, rerender } = await brief();
  expect(btn("Overnight").getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(btn("Overnight"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_overnight", { id: 7, on: true });
  expect(btn("Pause").getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(btn("Pause"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_paused", { id: 7, on: true });
  await rerender({ item: item({ overnight: true, paused: true }) });
  const overnight = btn("Overnight: starts between 1 and 4 am when nothing else is in progress");
  expect(overnight.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(overnight);
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_overnight", { id: 7, on: false });
  expect(btn("Resume").getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(btn("Resume"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_paused", { id: 7, on: false });
});

test("Do it now starts the item, and says Starting… while that command runs", async () => {
  const { p, rerender } = await brief();
  fireEvent.click(btn("Do it now"));
  expect(p.call).toHaveBeenLastCalledWith("start_queue_item_now", { id: 7 });
  await rerender({ running: "start_queue_item_now" });
  expect(btn("Starting…").disabled).toBe(true);
  await rerender({ running: undefined });
  expect(btn("Do it now").disabled).toBe(false);
});

test("Do it now stays Starting… and disabled while the back end starts the item's worker", async () => {
  await brief({ item: item({ id: 7, state: "queued", starting: true }) });
  expect(btn("Starting…").disabled).toBe(true);
});

test("while any command runs on a queued item, its buttons and menus are disabled and Do it now keeps its name", async () => {
  await brief({ running: "hold_queue_item", projects: [project("p", "This one"), project("q", "Other")] });
  expect(buttons().map((b) => [b.textContent, b.disabled])).toEqual([
    ["Request changes", true],
    ["Overnight", true],
    ["Pause", true],
    ["Do it now", true],
    ["Chat", true],
    ["Archive", true],
    ["Delete", true],
  ]);
  expect(screen.getAllByRole("combobox").map((s) => (s as HTMLSelectElement).disabled)).toEqual([true, true, true]);
  expect(screen.getAllByRole("radio").map((b) => (b as HTMLButtonElement).disabled)).toEqual([true, true]);
});

test("while a command runs on an item in any other state, its buttons are disabled", async () => {
  const { rerender } = await brief({ running: "x", item: item({ state: "hold" }) });
  expect(btn("Cancel").disabled).toBe(true);
  for (const state of ["checks", "failed", "work_failed"] as const) {
    await rerender({ running: "x", item: item({ state }) });
    expect(buttons().filter((b) => !b.disabled).map((b) => [state, b.textContent])).toEqual([]);
  }
  // Done, the held item's buttons work again; Send to triage waits for a note.
  await rerender({ running: undefined });
  expect(buttons().map((b) => [b.textContent, b.disabled])).toEqual([
    ["Cancel", false],
    ["Send to triage", true],
    ["Do it now", false],
    ["Chat", false],
    ["Archive", false],
    ["Delete", false],
  ]);
});
