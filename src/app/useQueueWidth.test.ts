// The desktop queue's width, shared by every project, and whether it is hidden, kept per project.
import { act, renderHook } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { QUEUE_BREAKS } from "../util";
import { OPEN_WIDTH, readQueueWidths, resize, shownWidth, useQueueWidth } from "./useQueueWidth";

beforeEach(() => localStorage.clear());

const endDrag = (w: number) => (w < QUEUE_BREAKS.hide ? 0 : w);

test("with nothing saved the queue shows at the default width in every project", () => {
  expect(readQueueWidths()).toEqual({ width: OPEN_WIDTH, dragged: null, hidden: [] });
});

test("a 0 an older version saved for every project shows the queue again at the default width", () => {
  localStorage.setItem("queueWidth", "0");
  expect(readQueueWidths().width).toBe(OPEN_WIDTH);
});

test("reads the saved width and hidden projects, dropping entries that are not project ids", () => {
  localStorage.setItem("queueWidth", "620");
  localStorage.setItem("queueHiddenProjects", JSON.stringify(["a", 3, null, "b"]));
  expect(readQueueWidths()).toEqual({ width: 620, dragged: null, hidden: ["a", "b"] });
});

test.each(["not json", '{"a":1}'])("a saved hidden list that is not a list (%s) hides no project", (saved) => {
  localStorage.setItem("queueHiddenProjects", saved);
  expect(readQueueWidths().hidden).toEqual([]);
});

test("a hidden project shows 0; another project, and no project, show the width", () => {
  const s = { width: 600, dragged: null, hidden: ["a"] };
  expect(shownWidth(s, "a")).toBe(0);
  expect(shownWidth(s, "b")).toBe(600);
  expect(shownWidth(s, null)).toBe(600);
});

test("a width under the hiding point is shown while dragging and leaves the saved width alone", () => {
  const s = resize({ width: 600, dragged: null, hidden: [] }, "a", 100);
  expect(s).toEqual({ width: 600, dragged: 100, hidden: [] });
  expect(shownWidth(s, "a")).toBe(100);
});

test("0 hides only the project's queue and keeps the width for the others", () => {
  const s = resize({ width: 600, dragged: 100, hidden: ["b"] }, "a", 0);
  expect(s).toEqual({ width: 600, dragged: null, hidden: ["b", "a"] });
});

test("0 with no project selected hides nothing", () => {
  expect(resize({ width: 600, dragged: 100, hidden: ["b"] }, null, 0)).toEqual({ width: 600, dragged: null, hidden: ["b"] });
});

test("a width at or over the hiding point shows the project's queue at that width", () => {
  expect(resize({ width: 600, dragged: 100, hidden: ["a", "b"] }, "a", QUEUE_BREAKS.hide)).toEqual({ width: QUEUE_BREAKS.hide, dragged: null, hidden: ["b"] });
});

test("hiding the queue in one project leaves it shown in another, and both survive a reload", () => {
  const { result, rerender } = renderHook(({ project }) => useQueueWidth(project), { initialProps: { project: "a" as string | null } });
  act(() => result.current[1](0));
  expect(result.current[0]).toBe(0);
  rerender({ project: "b" });
  expect(result.current[0]).toBe(OPEN_WIDTH);
  act(() => result.current[1](640));
  rerender({ project: "a" });
  expect(result.current[0]).toBe(0);

  const reloaded = renderHook(() => useQueueWidth("b"));
  expect(reloaded.result.current[0]).toBe(640);
  expect(renderHook(() => useQueueWidth("a")).result.current[0]).toBe(0);
});

test("a drag ended under the hiding point hides the queue and keeps the width from before the drag", () => {
  const { result } = renderHook(() => useQueueWidth("a"));
  act(() => result.current[1](700));
  act(() => result.current[1](90));
  expect(result.current[0]).toBe(90);
  act(() => result.current[1](endDrag));
  expect(result.current[0]).toBe(0);
  expect(localStorage.getItem("queueWidth")).toBe("700");
});

test("an arrow key's step and its drag end in one event read the stepped width", () => {
  const { result } = renderHook(() => useQueueWidth("a"));
  act(() => {
    result.current[1](QUEUE_BREAKS.hide - 5);
    result.current[1](endDrag);
  });
  expect(result.current[0]).toBe(0);
});
