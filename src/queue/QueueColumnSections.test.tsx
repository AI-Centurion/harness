import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, show, li, section, heading } from "./QueueColumn.helpers";

// --- sections ---

test("an empty queue has Working, Next, Overnight and Archive, each with its line for no items", () => {
  show();
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["In progress", "Todo", "Overnight", "Archive"]);
  expect(heading("In progress").className).toBe("queue-heading-working");
  expect(heading("Todo").className).toBe("queue-heading-unread");
  expect(heading("Overnight").className).toBe("queue-heading-unread");
  expect(["working", "next", "overnight"].map((to) => section(to).querySelector(".queue-empty")!.textContent)).toEqual(["Nothing running", "Nothing waiting", "Starts between 1 and 4 am when nothing else is in progress"]);
  expect(document.querySelector("#queue .list")).toBeNull();
  expect(section("working").className).toBe("queue-section");
});

test("puts each item in its section", () => {
  const items = [
    item({ id: 101, state: "review" }),
    item({ id: 102, state: "working" }),
    item({ id: 103, state: "checks" }),
    item({ id: 104, state: "queued" }),
    item({ id: 105, state: "clarify" }),
    item({ id: 106, state: "queued", overnight: true }),
    item({ id: 107, state: "working", overnight: true }),
    item({ id: 108, state: "failed" }),
  ];
  show({ items });
  expect(screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent)).toEqual(["Review", "In progress", "Todo", "Clarify", "Overnight", "Archive"]);
  expect(heading("Review").className).toBe("queue-heading-review");
  expect(heading("Clarify").className).toBe("queue-heading-clarify");
  expect(["Review", "In progress", "Todo", "Clarify", "Overnight"].map((label) => heading(label).dataset.count)).toEqual(["1", "3", "2", "1", "1"]);
  expect(document.querySelector(".queue-empty")).toBeNull();
  const ids = (el: Element) => [...el.querySelectorAll("li")].map((l) => Number(l.dataset.id));
  expect(ids(heading("Review").closest("section")!)).toEqual([101]);
  expect(ids(section("working"))).toEqual([102, 103, 107]);
  expect(ids(section("next"))).toEqual([104, 108]);
  expect(ids(heading("Clarify").closest("section")!)).toEqual([105]);
  expect(ids(section("overnight"))).toEqual([106]);
  // Only rows without a worker take a drop, and only in Next and Overnight.
  expect(li(101).dataset.to).toBeUndefined();
  expect(li(102).dataset.to).toBeUndefined();
  expect(li(104).dataset.to).toBe("next");
  expect(li(105).dataset.to).toBeUndefined();
  expect(li(106).dataset.to).toBe("overnight");
});

test("a queued item whose worker is starting is under In progress, says Starting, and cannot be dragged", () => {
  show({ items: [item({ id: 201, state: "queued", starting: true }), item({ id: 202, state: "queued", overnight: true, starting: true }), item({ id: 203, state: "queued" })] });
  const ids = (el: Element) => [...el.querySelectorAll("li")].map((l) => Number(l.dataset.id));
  expect(ids(section("working"))).toEqual([201, 202]);
  expect(ids(section("next"))).toEqual([203]);
  expect(ids(section("overnight"))).toEqual([]);
  expect(li(201).querySelector(".queue-state")!.textContent).toContain("Starting");
  expect(li(201).querySelector(".queue-state .spinner")).not.toBeNull();
  expect(li(203).querySelector(".queue-state")).toBeNull();
  expect(li(201).dataset.movable).toBeUndefined();
  expect(li(201).dataset.to).toBeUndefined();
  expect(li(203).dataset.movable).toBe("true");
});

test("sets how many of the project's items are worked on at a time", () => {
  const { p, rerender } = show({ limit: [2, 4] });
  const select = screen.getByRole("combobox", { name: /^Work in Progress Limit/ }) as HTMLSelectElement;
  expect(select.closest("label")!.title).toBe("The most items of this project worked on at a time");
  expect([...select.options].map((o) => o.value)).toEqual(["0", "1", "2", "3", "4"]);
  expect([...select.options].map((o) => o.textContent)).toEqual(["0", "1", "2", "3", "4"]);
  expect(select.value).toBe("2");
  fireEvent.change(select, { target: { value: "3" } });
  expect(p.call).toHaveBeenCalledWith("set_queue_working_limit", { project: p.project, n: 3 });
  rerender({ limit: null });
  expect(screen.queryByRole("combobox", { name: /^Work in Progress Limit/ })).toBeNull();
});
