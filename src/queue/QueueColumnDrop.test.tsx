import { act, fireEvent } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { li, section, btn, under, down, moveTo, up, dragSetup } from "./QueueColumn.helpers";

test("a row in Next shows the drop on the row, not the section", () => {
  const { tickets } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(tickets, 10, 30);
  expect(section("next").className).toBe("queue-section");
  under(li(53));
  moveTo(tickets, 10, 31);
  expect(section("overnight").className).toBe("queue-section");
  expect(li(53).className).toBe("queue-item queued movable drop");
});

test("dropping outside any section, or with nothing under the pointer, does nothing", () => {
  const { tickets, p } = dragSetup();
  under(document.querySelector(".queue-head"));
  down(li(51));
  moveTo(tickets, 10, 30);
  up(tickets);
  under(null);
  down(li(51));
  moveTo(tickets, 10, 30);
  up(tickets);
  expect(p.call).not.toHaveBeenCalled();
});

test("a row under the pointer that takes no drop counts as its section", () => {
  const { tickets, p } = dragSetup();
  under(li(54));
  down(li(51));
  moveTo(tickets, 10, 30);
  expect(section("working").className).toBe("queue-section drop");
  up(tickets);
  expect(p.call).toHaveBeenCalledWith("start_queue_item", { id: 51 });
});

test("only a left mouse press on a movable row, outside menus and links, starts a drag", () => {
  const { tickets, p } = dragSetup();
  under(li(51));
  const tries: [Element, Partial<PointerEventInit>][] = [
    [li(52), { button: 2 }],
    [li(52), { pointerType: "touch" }],
    [li(54), {}],
    [li(52).querySelector("select")!, {}],
    [tickets.querySelector("h3")!, {}],
  ];
  for (const [el, over] of tries) {
    down(el, over);
    moveTo(tickets, 10, 40);
    expect(document.querySelector(".dragging")).toBeNull();
    up(tickets);
  }
  expect(p.call).not.toHaveBeenCalled();
  // A move without a press first does nothing.
  moveTo(tickets, 50, 50);
  expect(document.querySelector(".dragging")).toBeNull();
});

test("a press released outside the queue ends the drag on the next move", () => {
  const { tickets, p } = dragSetup();
  under(li(51));
  down(li(52));
  moveTo(tickets, 10, 40, 0);
  expect(document.querySelector(".dragging")).toBeNull();
  moveTo(tickets, 10, 50);
  expect(document.querySelector(".dragging")).toBeNull();
  up(tickets);
  expect(p.call).not.toHaveBeenCalled();
});

test("the click that ends a drag does not open the item; the next one does", async () => {
  vi.useFakeTimers();
  try {
    const { tickets, p } = dragSetup();
    under(li(51));
    const title = btn("T52 B", li(52));
    down(title);
    moveTo(tickets, 10, 40);
    up(tickets);
    fireEvent.click(title);
    expect(p.onOpen).not.toHaveBeenCalled();
    act(() => vi.runAllTimers());
    fireEvent.click(title);
    expect(p.onOpen).toHaveBeenCalledWith(52, true);
    // A press without a drag is a click.
    down(title);
    up(tickets);
    fireEvent.click(title);
    expect(p.onOpen).toHaveBeenCalledTimes(2);
  } finally {
    vi.useRealTimers();
  }
});
