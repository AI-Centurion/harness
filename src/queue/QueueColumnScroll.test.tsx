import { afterEach, expect, test } from "vitest";
import { item, li, show } from "./QueueColumn.helpers";

// --- scrolling to an added item ---

test("scrolls to the bottom once the item the user added arrives", () => {
  const a = item();
  const { tickets, rerender } = show({ items: [a] });
  let top = 0;
  Object.defineProperty(tickets, "scrollTop", { get: () => top, set: (v) => { top = v; }, configurable: true });
  tickets.scrollTo = ((o: ScrollToOptions) => void (top = o.top ?? 0)) as typeof tickets.scrollTo;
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

// --- scrolling to the ticket the main pane is about ---

afterEach(() => void delete (Element.prototype as Partial<Element>).scrollIntoView);

test("the open ticket is selected, and scrolled to only when it changes, and only as far as needed", () => {
  const a = item();
  const b = item();
  const scrolled: [number, ScrollIntoViewOptions][] = [];
  Element.prototype.scrollIntoView = function (this: Element, o) {
    scrolled.push([Number(this.getAttribute("data-id")), o as ScrollIntoViewOptions]);
  };
  const { rerender } = show({ items: [a, b] });
  rerender({ items: [a, b], open: b.id });
  expect(li(b.id).classList).toContain("open");
  expect(scrolled).toEqual([[b.id, { block: "nearest", behavior: "smooth" }]]);
  // A queue poll does not scroll again.
  rerender({ items: [a, b, item()], open: b.id });
  expect(scrolled).toHaveLength(1);
  rerender({ items: [a, b], open: a.id });
  expect(li(a.id).classList).toContain("open");
  expect(li(b.id).classList).not.toContain("open");
  expect(scrolled[1]).toEqual([a.id, { block: "nearest", behavior: "smooth" }]);
});

test("on the phone, the open ticket is centred", () => {
  const a = item();
  const scrolled: ScrollIntoViewOptions[] = [];
  Element.prototype.scrollIntoView = (o) => void scrolled.push(o as ScrollIntoViewOptions);
  show({ items: [a], phone: true }).rerender({ items: [a], phone: true, open: a.id });
  expect(scrolled).toEqual([{ block: "center", behavior: "smooth" }]);
});

test("an open Archive, which folds the list away, closes before the open ticket is scrolled to", () => {
  localStorage.setItem("queueArchive:proj", "1");
  const a = item();
  const scrolled: number[] = [];
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolled.push(Number(this.getAttribute("data-id")));
  };
  const { aside, rerender } = show({ items: [a] });
  expect(aside.classList).toContain("archive-open");
  rerender({ items: [a], open: a.id });
  expect(aside.classList).not.toContain("archive-open");
  expect(scrolled).toEqual([a.id]);
});

// --- restoring the saved scroll ---

test("the saved scroll is restored once the queue has an item, not while it is empty", () => {
  localStorage.setItem("queueScroll:proj", "120");
  const { tickets, rerender } = show({ items: [] });
  let top = 0;
  Object.defineProperty(tickets, "scrollTop", { get: () => top, set: (v) => { top = v; }, configurable: true });
  rerender({ items: [] });
  expect(top).toBe(0);
  rerender({ items: [item()] });
  expect(top).toBe(120);
});
