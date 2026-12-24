import { act, fireEvent } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { li, section, under, capture, down, moveTo, up, dragSetup } from "./QueueColumn.helpers";

test("dragging a row onto another moves it before that row", () => {
  const { tickets, p } = dragSetup();
  under(li(51));
  down(li(52).querySelector(".queue-title")!);
  moveTo(tickets, 12, 13);
  expect(document.elementFromPoint).not.toHaveBeenCalled();
  expect(li(52).className).not.toContain("dragging");
  moveTo(tickets, 10, 20);
  expect(capture).toHaveBeenCalledTimes(1);
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 20);
  expect(li(52).className).toBe("queue-item queued movable dragging");
  expect(li(51).className).toBe("queue-item queued movable drop");
  expect(section("next").className).toBe("queue-section");
  moveTo(tickets, 10, 25);
  expect(capture).toHaveBeenCalledTimes(1);
  expect(requestAnimationFrame).toHaveBeenCalledTimes(1);
  up(tickets);
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenCalledWith("move_queue_item", { id: 52, before: 51 });
  expect(li(52).className).toBe("queue-item queued movable");
  expect(cancelAnimationFrame).toHaveBeenCalled();
});

test("a drag starts once the pointer goes 5 px in either direction", () => {
  const { tickets } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(tickets, 14, 14);
  expect(li(52).className).not.toContain("dragging");
  moveTo(tickets, 15, 10);
  expect(li(52).className).toContain("dragging");
  fireEvent.pointerCancel(tickets);
  expect(li(52).className).not.toContain("dragging");
  down(li(52));
  moveTo(tickets, 10, 5);
  expect(li(52).className).toContain("dragging");
});

test("dropping a row on itself moves nothing", () => {
  const { tickets, p } = dragSetup();
  under(li(52));
  down(li(52));
  moveTo(tickets, 10, 30);
  expect(li(52).className).toBe("queue-item queued movable dragging");
  up(tickets);
  expect(p.call).not.toHaveBeenCalled();
});

test("dropping on Working starts the item, unless its triage failed", () => {
  const { tickets, p } = dragSetup();
  under(section("working"));
  down(li(51));
  moveTo(tickets, 10, 30);
  expect(section("working").className).toBe("queue-section drop");
  up(tickets);
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenCalledWith("start_queue_item", { id: 51 });
  down(li(55));
  moveTo(tickets, 10, 30);
  up(tickets);
  expect(p.call).toHaveBeenCalledTimes(1);
});

test("dropping into Overnight marks the item overnight, and back into Next unmarks it", async () => {
  const { tickets, p } = dragSetup();
  under(section("overnight"));
  down(li(51));
  moveTo(tickets, 10, 30);
  expect(section("overnight").className).toBe("queue-section drop");
  expect(section("next").className).toBe("queue-section");
  await act(async () => void up(tickets));
  expect(vi.mocked(p.call).mock.calls).toEqual([
    ["set_queue_item_overnight", { id: 51, on: true }],
    ["move_queue_item", { id: 51, before: null }],
  ]);
  vi.mocked(p.call).mockClear();
  under(section("next"));
  down(li(53));
  moveTo(tickets, 10, 30);
  expect(section("next").className).toBe("queue-section drop");
  await act(async () => void up(tickets));
  expect(vi.mocked(p.call).mock.calls).toEqual([
    ["set_queue_item_overnight", { id: 53, on: false }],
    ["move_queue_item", { id: 53, before: null }],
  ]);
  vi.mocked(p.call).mockClear();
  // Within its own section it only moves.
  under(section("next"));
  down(li(51));
  moveTo(tickets, 10, 30);
  await act(async () => void up(tickets));
  expect(vi.mocked(p.call).mock.calls).toEqual([["move_queue_item", { id: 51, before: null }]]);
  vi.mocked(p.call).mockClear();
  under(section("overnight"));
  down(li(53));
  moveTo(tickets, 10, 30);
  await act(async () => void up(tickets));
  expect(vi.mocked(p.call).mock.calls).toEqual([["move_queue_item", { id: 53, before: null }]]);
});
