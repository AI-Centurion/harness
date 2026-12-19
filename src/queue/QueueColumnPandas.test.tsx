import { fireEvent } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, show, section, btn, pandas } from "./QueueColumn.helpers";

test("the Todo heading shows one sad panda for each full limit, with what is full as its hover text", () => {
  show({ items: [item({ waiting: "all 4 in use" })], full: { agents: [4, 4], wip: [2, 2], trees: [5, 4] } });
  expect(pandas()).toEqual([
    ["robot", "All 4 workers busy"],
    ["wip", "All 2 of this project's workers busy"],
    ["folder", "All 4 working trees in use"],
  ]);
  // Each draws its badge; the WIP one says so in letters.
  expect(section("next").querySelectorAll("h3 .panda-mark")).toHaveLength(3);
  expect(section("next").querySelector('[data-mark="wip"] text')!.textContent).toBe("WIP");
  // Only Next's heading, never Overnight's or a row.
  expect(section("overnight").querySelector(".sad-panda")).toBeNull();
  expect(document.querySelectorAll(".sad-panda")).toHaveLength(3);
});

test("the Todo heading shows only the full limits' pandas, and none while every limit has room", () => {
  const { rerender } = show({ full: { agents: null, wip: null, trees: [4, 4] } });
  expect(pandas()).toEqual([["folder", "All 4 working trees in use"]]);
  rerender({ full: { agents: null, wip: null, trees: null } });
  expect(pandas()).toEqual([]);
  expect(section("next").querySelector(".queue-pandas")).toBeNull();
  rerender({ full: null });
  expect(pandas()).toEqual([]);
});

test("the pandas stay on Next's heading while Archive is open", () => {
  show({ full: { agents: [3, 3], wip: null, trees: null } });
  fireEvent.click(btn("Archive"));
  expect(btn("Todo")).toBeTruthy();
  expect(pandas()).toEqual([["robot", "All 3 workers busy"]]);
});
