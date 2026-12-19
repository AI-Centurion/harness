import { within } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, show, li, section, pandas } from "./QueueColumn.helpers";

test("the Todo and Overnight headings show a panda while one of their items waits for memory, and no row does", () => {
  show({ items: [item({ id: 1, waiting: "Memory is short" }), item({ id: 2, waiting: "all 4 in use", overnight: true })] });
  const panda = section("next").querySelector("h3 svg.sad-panda")!;
  expect(panda.getAttribute("data-mark")).toBe("memory");
  expect(panda.getAttribute("aria-label")).toBe("Memory is short");
  expect(panda.querySelector("title")!.textContent).toBe("Memory is short");
  expect(li(1).querySelector(".sad-panda")).toBeNull();
  // A wait for a working tree marks neither Overnight's heading nor its row.
  expect(section("overnight").querySelector(".sad-panda")).toBeNull();
  expect(li(2).querySelector(".sad-panda")).toBeNull();
});

test("Overnight's heading shows the memory panda for its own items, and the full limits stay on Next", () => {
  show({ items: [item({ id: 1, waiting: "Memory is short", overnight: true })], full: { agents: [4, 4], wip: null, trees: null } });
  expect(pandas()).toEqual([["robot", "All 4 workers busy"]]);
  const overnight = Array.from(section("overnight").querySelectorAll("h3 svg.sad-panda"), (s) => s.getAttribute("data-mark"));
  expect(overnight).toEqual(["memory"]);
});

test("the Todo heading shows the memory panda after the full limits' pandas", () => {
  show({ items: [item({ waiting: "Memory is short" })], full: { agents: null, wip: null, trees: [4, 4] } });
  expect(pandas()).toEqual([
    ["folder", "All 4 working trees in use"],
    ["memory", "Memory is short"],
  ]);
});

test("the state line marks what waits, what is unread and the item's kind, and no panda where it waits for a tree", () => {
  const items = [
    item({ id: 1, agent_asking: true, waiting: "all 4 in use", category: "bug", overnight: true }),
    item({ id: 2, state: "clarify", category: "feature" }),
    item({ id: 3, category: "chore", paused: true }),
  ];
  show({ items, unread: new Set(["q\n2"]) });
  const s1 = li(1).querySelector(".queue-state")!;
  expect(s1.querySelector(".dot")).toBeNull();
  expect(li(1).querySelector('.gutter > [aria-label="Waiting for you"]')!.className).toBe("dot");
  expect(li(1).querySelector('[aria-label="Unread"]')).toBeNull();
  expect(li(1).className).toBe("has-orb queue-item queued movable");
  expect(s1.querySelector(".sad-panda")).toBeNull();
  expect(s1.querySelector(".kind-bug")!.textContent).toBe("Bug");
  expect(s1.querySelector(".kind-overnight")!.textContent).toBe("Overnight");
  expect(s1.textContent).toBe("T1 QueuedBugOvernight");
  const s2 = li(2).querySelector(".queue-state")!;
  expect(li(2).querySelector('.gutter > [aria-label="Waiting for you"]')).toBeTruthy();
  expect(li(2).querySelector('.gutter > [aria-label="Unread"]')!.className).toBe("dot unread");
  expect(s2.querySelector(".kind-feature")!.textContent).toBe("Feature");
  expect(s2.querySelector(".sad-panda")).toBeNull();
  const s3 = li(3).querySelector(".queue-state")!;
  expect(li(3).querySelector(".dot")).toBeNull();
  expect(s3.textContent).toBe("T3 QueuedChorePaused");
  expect(s3.querySelector(".kind-paused")!.textContent).toBe("Paused");
  expect(li(3).className).toBe("queue-item queued paused movable");
});

test("a triaging row spins and says what the triager does", () => {
  show({ items: [item({ id: 1, state: "triaging", step: "Reading" }), item({ id: 2, state: "triaging" })] });
  const s1 = li(1).querySelector(".queue-state")!;
  expect(s1.querySelector(".spinner")!.getAttribute("aria-hidden")).toBe("true");
  expect(s1.querySelector(".queue-step")!.textContent).toBe(": Reading");
  expect(s1.textContent).toBe("T1 Triaging: Reading");
  expect(li(2).querySelector(".queue-step")).toBeNull();
  expect(li(2).className).toBe("queue-item triaging movable");
  // Triaging rows are neither queued nor hold: the state line and the links, no menus.
  expect(within(li(2)).queryByRole("combobox")).toBeNull();
  expect(li(2).querySelector(".queue-meta > .queue-lead > .queue-state")).toBeTruthy();
});

test("marks Fable's rows and the open one", () => {
  show({ items: [item({ id: 1, model: "fable" }), item({ id: 2, model: "opus" })], open: 2 });
  expect(li(1).className).toBe("queue-item queued fable movable");
  expect(li(2).className).toBe("queue-item queued movable open");
});
