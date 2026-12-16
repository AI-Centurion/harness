import { act, fireEvent, screen, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { item, show, li, section, btn, under, down, moveTo, up, dragSetup } from "./QueueColumn.helpers";

// --- a command running on an item or the project ---

const busyOn = (items: [number, string][], project = false) => ({ items: new Map(items), project });

test("a row with a command running says it is busy and disables its buttons and menus, not its links", () => {
  show({ items: [item({ id: 81, state: "work_failed" }), item({ id: 82, state: "proposed" }), item({ id: 83 }), item({ id: 84, state: "failed" })], busy: busyOn([[81, "retry_work"], [82, "x"], [83, "x"], [84, "x"]]) });
  expect(li(81).getAttribute("aria-busy")).toBe("true");
  expect([btn("Retry", li(81)).disabled, btn("Delete", li(81)).disabled]).toEqual([true, true]);
  expect([btn("Add", li(82)).disabled, btn("Discard", li(82)).disabled]).toEqual([true, true]);
  expect(within(li(83)).getAllByRole("combobox").map((s) => (s as HTMLSelectElement).disabled)).toEqual([true, true]);
  expect(btn("Ticket", li(83)).disabled).toBe(false);
  expect(btn("Retry", li(84)).disabled).toBe(true);
});

test("a row with no command running is not busy", () => {
  show({ items: [item({ id: 85, state: "stopped" })], busy: busyOn([[99, "x"]]) });
  expect(li(85).hasAttribute("aria-busy")).toBe(false);
  expect(btn("Retry", li(85)).disabled).toBe(false);
});

test("while a command runs on the project, Pause and the working limit are disabled", () => {
  const { rerender } = show({ limit: [2, 4], busy: busyOn([], true) });
  const limit = () => screen.getByRole("combobox", { name: /^Work in Progress Limit/ }) as HTMLSelectElement;
  expect(btn("Pause the queue").disabled).toBe(true);
  expect(limit().disabled).toBe(true);
  rerender({ busy: busyOn([]) });
  expect(btn("Pause the queue").disabled).toBe(false);
  expect(limit().disabled).toBe(false);
});

test("on the phone, Move to top and Move to bottom move an item, and are disabled while a command runs on it", () => {
  localStorage.setItem("queueArchive:proj", "1");
  const items = [item({ id: 86 }), item({ id: 87 })];
  const { p, rerender } = show({ items, phone: true });
  expect([btn("Move to top", li(86)).disabled, btn("Move to bottom", li(86)).disabled]).toEqual([true, false]);
  fireEvent.click(btn("Move to top", li(87)));
  expect(p.call).toHaveBeenLastCalledWith("move_queue_item", { id: 87, before: 86 });
  fireEvent.click(btn("Move to bottom", li(86)));
  expect(p.call).toHaveBeenLastCalledWith("move_queue_item", { id: 86, before: null });
  rerender({ busy: busyOn([[87, "x"]]) });
  expect([btn("Move to top", li(87)).disabled, btn("Move to bottom", li(87)).disabled]).toEqual([true, true]);
});

test("a drop into Overnight does not move the item when marking it overnight failed", async () => {
  const call = vi.fn(async (cmd: string) => cmd !== "set_queue_item_overnight");
  const { aside } = dragSetup({ call });
  under(section("overnight"));
  down(li(51));
  moveTo(aside, 10, 30);
  await act(async () => void up(aside));
  expect(call.mock.calls).toEqual([["set_queue_item_overnight", { id: 51, on: true }]]);
});
