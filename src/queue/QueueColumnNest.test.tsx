import { act } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { li, section, under, down, moveTo, up, dragSetup, show, item } from "./QueueColumn.helpers";

// Row `id` spans y 0 to 40, so its middle half is y 10 to 30.
const rowBox = (id: number) => (li(id).getBoundingClientRect = () => ({ top: 0, bottom: 40, left: 0, right: 200, width: 200, height: 40, x: 0, y: 0, toJSON() {} }));

test("dropping a row on the middle of another nests it under that one", () => {
  const { tickets, p } = dragSetup();
  rowBox(51);
  under(li(51));
  down(li(52));
  moveTo(tickets, 10, 20);
  expect(li(51).className).toBe("queue-item queued movable nest-drop");
  up(tickets);
  expect(p.call).toHaveBeenCalledWith("nest_item", { id: 52, lead: 51 });
  // Near its top edge it moves before it, as before.
  down(li(52));
  moveTo(tickets, 10, 5);
  expect(li(51).className).toBe("queue-item queued movable drop");
});

test("a ticket that works on a pull request, or is itself nested, takes no nested ticket", () => {
  const items = [item({ id: 61, kind: "checks" }), item({ id: 62, lead_id: 63 }), item({ id: 63 })];
  show({ items });
  expect(li(61).dataset.lead).toBeUndefined();
  expect(li(62).dataset.lead).toBeUndefined();
  expect(li(63).dataset.lead).toBe("true");
});

test("nested tickets are listed indented under their lead, and in its section", () => {
  const items = [item({ id: 71 }), item({ id: 72, lead_id: 73 }), item({ id: 73, overnight: true }), item({ id: 74, lead_id: 99 })];
  show({ items });
  const ids = (to: string) => [...section(to).querySelectorAll<HTMLElement>("li.queue-item")].map((l) => Number(l.dataset.id));
  expect(ids("next")).toEqual([71, 74]);
  expect(ids("overnight")).toEqual([73, 72]);
  expect(li(72).className).toContain("nested");
  expect(li(74).className).not.toContain("nested");
});

test("dragging a nested ticket out of its bundle un-nests it, then moves it", async () => {
  const items = [item({ id: 81 }), item({ id: 82 }), item({ id: 83, lead_id: 82 })];
  const { tickets, p } = show({ items });
  under(li(81));
  down(li(83));
  moveTo(tickets, 10, 30);
  await act(async () => void up(tickets));
  expect(vi.mocked(p.call).mock.calls).toEqual([
    ["unnest_item", { id: 83 }],
    ["move_queue_item", { id: 83, before: 81 }],
  ]);
});
