import { expect, test } from "vitest";
import { item, show } from "./QueueColumn.helpers";

// --- scrolling to an added item ---

test("scrolls to the bottom once the item the user added arrives", () => {
  const a = item();
  const { tickets, rerender } = show({ items: [a] });
  let top = 0;
  Object.defineProperty(tickets, "scrollTop", { get: () => top, set: (v) => (top = v), configurable: true });
  Object.defineProperty(tickets, "scrollHeight", { value: 500, configurable: true });
  // A new item that the user did not add does not scroll.
  const b = item();
  rerender({ items: [a, b] });
  expect(top).toBe(0);
  rerender({ items: [a, b], added: 1 });
  expect(top).toBe(0);
  rerender({ items: [a, b, item()], added: 1 });
  expect(top).toBe(500);
  top = 7;
  rerender({ items: [a, b, item(), item()], added: 1 });
  expect(top).toBe(7);
});
