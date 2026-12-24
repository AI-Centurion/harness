import { act } from "@testing-library/react";
import { expect, test } from "vitest";
import { show, li, frames, under, down, moveTo, up, dragSetup, box } from "./QueueColumn.helpers";

const frame = () => act(() => frames.shift()!(0));

test("the pane scrolls down near its bottom edge and keeps the drop under the pointer", () => {
  const { tickets } = dragSetup();
  const top = box(tickets, 1000);
  under(li(51));
  down(li(52));
  moveTo(tickets, 10, 290);
  expect(frames).toHaveLength(1);
  frame();
  expect(top()).toBe(11.25); // 10 px from the edge: (30 / 40) * 15
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 290);
  expect(frames).toHaveLength(1);
  moveTo(tickets, 10, 400);
  frame();
  expect(top()).toBe(26.25); // past the edge: the full 15 px
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 299);
  frame();
  expect(top()).toBe(41.25);
});

test("the pane scrolls up near its top edge", () => {
  const { tickets } = dragSetup();
  const top = box(tickets, 1000);
  tickets.scrollTop = 100;
  under(li(51));
  down(li(52));
  moveTo(tickets, 10, 120);
  frame();
  expect(top()).toBe(92.5); // 20 px from the edge: (20 / 40) * 15 up
  moveTo(tickets, 10, 50);
  frame();
  expect(top()).toBe(77.5);
  expect(document.elementFromPoint).toHaveBeenLastCalledWith(10, 101);
});

test("the pane stops scrolling away from the edges, at the end, and once the drag ends", () => {
  const { tickets } = dragSetup();
  const top = box(tickets, 10);
  under(li(51));
  down(li(52));
  // 40 px from the edge is outside it.
  moveTo(tickets, 10, 260);
  frame();
  expect(top()).toBe(0);
  expect(frames).toHaveLength(0);
  // A new frame starts once the last one stopped.
  moveTo(tickets, 10, 299);
  expect(frames).toHaveLength(1);
  frame();
  expect(top()).toBe(10);
  expect(frames).toHaveLength(1);
  frame(); // at the end: the pane does not move, so the frames stop
  expect(top()).toBe(10);
  expect(frames).toHaveLength(0);
  moveTo(tickets, 10, 299.5);
  expect(frames).toHaveLength(1);
  up(tickets);
  tickets.scrollTop = 0;
  frame();
  expect(top()).toBe(0);
  expect(frames).toHaveLength(0);
});

test("unmounting stops the scrolling frame", () => {
  const { unmount } = show();
  unmount();
  expect(cancelAnimationFrame).toHaveBeenCalled();
});
