import { fireEvent } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, show, li } from "./QueueColumn.helpers";

// --- tiles ---

test("a tile shows the title, its marks in the hover text, and opens like the row", () => {
  const items = [
    item({ id: 41, agent_asking: true, category: "bug", model: "opus", persona: "dev", size: "small", description: "Tile one", waiting: "busy" }),
    item({ id: 42, state: "clarify" }),
    item({ id: 43, state: "review", pr_number: 5, pr_folder: "/r" }),
    item({ id: 44, state: "working" }),
    item({ id: 45, model: "fable" }),
  ];
  const { p } = show({ items, unread: new Set(["q\n42"]), width: 300 });
  const t1 = li(41);
  expect(t1.title).toBe("T41, Waiting for you, Queued, Bug, opus, dev, small");
  expect(t1.textContent).toBe("T41 Tile one");
  expect(t1.querySelector(".sad-panda")).toBeNull();
  expect(t1.querySelector('.dot[aria-label="Waiting for you"]')).toBeTruthy();
  expect(t1.querySelector(".queue-state")).toBeNull();
  expect(t1.dataset.to).toBe("next");
  expect(t1.dataset.movable).toBe("true");
  expect(t1.className).toBe("has-orb queue-item queued movable");
  const t2 = li(42);
  expect(t2.title).toBe("T42, Waiting for you, Unread, Questions for you");
  expect(t2.querySelector(".dot.unread")).toBeTruthy();
  expect(t2.querySelector(".sad-panda")).toBeNull();
  fireEvent.click(t2);
  expect(p.onOpen).toHaveBeenLastCalledWith(42);
  expect(li(45).title).toBe("T45, Queued, fable");
  expect(li(45).querySelector(".dot")).toBeNull();
  expect(li(43).dataset.to).toBeUndefined();
  fireEvent.click(t1);
  expect(p.onOpen).toHaveBeenLastCalledWith(41, true);
  fireEvent.click(li(43));
  expect(p.onPr).toHaveBeenLastCalledWith(5, "/r");
  fireEvent.click(li(44));
  expect(p.onOpen).toHaveBeenLastCalledWith(44);
});
