import { afterEach, expect, test } from "vitest";
import { item, li, show } from "./QueueColumn.helpers";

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

// --- scrolling to the ticket of the pull request the main pane shows ---

afterEach(() => void delete (Element.prototype as Partial<Element>).scrollIntoView);

test("the ticket of the shown pull request is selected, and scrolled to only when it changes, and only as far as needed", () => {
  const a = item();
  const b = item();
  const scrolled: [number, ScrollIntoViewOptions][] = [];
  Element.prototype.scrollIntoView = function (this: Element, o) {
    scrolled.push([Number(this.getAttribute("data-id")), o as ScrollIntoViewOptions]);
  };
  const { rerender } = show({ items: [a, b] });
  rerender({ items: [a, b], prTicket: b.id });
  expect(li(b.id).classList).toContain("open");
  expect(scrolled).toEqual([[b.id, { block: "nearest" }]]);
  // A queue poll does not scroll again; a ticket the user opened wins and is not scrolled to on the desktop.
  rerender({ items: [a, b, item()], prTicket: b.id });
  rerender({ items: [a, b], prTicket: b.id, open: a.id });
  expect(li(a.id).classList).toContain("open");
  expect(li(b.id).classList).not.toContain("open");
  expect(scrolled).toHaveLength(1);
});

test("on the phone, the shown pull request's ticket is centred", () => {
  const a = item();
  const scrolled: ScrollIntoViewOptions[] = [];
  Element.prototype.scrollIntoView = (o) => void scrolled.push(o as ScrollIntoViewOptions);
  show({ items: [a], phone: true }).rerender({ items: [a], phone: true, prTicket: a.id });
  expect(scrolled).toEqual([{ block: "center" }]);
});

test("an open Archive, which folds the list away, closes before the shown pull request's ticket is scrolled to", () => {
  localStorage.setItem("queueArchive:proj", "1");
  const a = item();
  const scrolled: number[] = [];
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolled.push(Number(this.getAttribute("data-id")));
  };
  const { aside, rerender } = show({ items: [a] });
  expect(aside.classList).toContain("archive-open");
  rerender({ items: [a], prTicket: a.id });
  expect(aside.classList).not.toContain("archive-open");
  expect(scrolled).toEqual([a.id]);
});
