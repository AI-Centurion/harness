import { fireEvent, render, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { BriefView } from "../queue";
import { item, chat, show, li, btn } from "./QueueColumn.helpers";

// --- rows ---

test("a queued row shows its number, state and brief, and no menus", () => {
  const q = item({ id: 12, description: "Fix it", model: "opus", size: "small" });
  const { p } = show({ items: [q] });
  const row = li(12);
  expect(row.className).toBe("queue-item queued movable");
  expect(row.dataset.movable).toBe("true");
  expect(row.querySelector(".queue-state")).toBeNull();
  expect(within(row).queryByRole("combobox")).toBeNull();
  expect(row.querySelector(".queue-blocked")).toBeNull();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(12, true);
  const title = btn("T12 Fix it", row);
  expect(title.className).toBe("queue-title");
  expect(row.title).toBe("Show the ticket");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(2);
  expect(p.onOpen).toHaveBeenLastCalledWith(12, true);
});

// An item marked overnight after it stopped or failed, or one whose triage failed, waits in
// Overnight without a worker: its brief can still change its model, persona and size there.
const OVERNIGHT_WAITING = ["stopped", "work_failed", "failed"] as const;

const devPersona = [{ name: "dev", description: "", model: "", tools: "", body: "", role: "" }];

const changeMenus = (el: HTMLElement) => {
  fireEvent.change(within(el).getByRole("combobox", { name: "Model" }), { target: { value: "haiku" } });
  fireEvent.change(within(el).getByRole("combobox", { name: "Persona" }), { target: { value: "dev" } });
  fireEvent.change(within(el).getByRole("combobox", { name: "Size" }), { target: { value: "large" } });
};

const menuCalls = (id: number) => [
  ["set_queue_item", { id, field: "model", value: "haiku" }],
  ["set_queue_item", { id, field: "persona", value: "dev" }],
  ["set_queue_item", { id, field: "size", value: "large" }],
];

test.each(OVERNIGHT_WAITING)("a %s row in Overnight has no menus", (state) => {
  show({ items: [item({ id: 40, state, overnight: true, size: "small" })] });
  expect(li(40).closest("section")!.dataset.to).toBe("overnight");
  expect(within(li(40)).queryByRole("combobox")).toBeNull();
});

test.each(OVERNIGHT_WAITING)("the brief of a %s item has the model, persona and size menus in Overnight and not in Next", (state) => {
  const call = vi.fn(async (_cmd: string, _args: Record<string, unknown>) => true);
  const view = (overnight: boolean) => (
    <BriefView item={item({ id: 43, state, overnight, size: "small" })} error={null} personas={devPersona} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { container, rerender } = render(view(true));
  changeMenus(container.querySelector(".queue-badges")!);
  expect(call.mock.calls.filter(([cmd]) => cmd === "set_queue_item")).toEqual(menuCalls(43));
  rerender(view(false));
  for (const name of ["Model", "Persona", "Size"]) expect(within(container).queryByRole("combobox", { name })).toBeNull();
});

test("a working row whose agent is compacting says so after its state, with a spinner", () => {
  show({ items: [item({ id: 30, state: "working", agent_working: true, agent_compacting: true, step: "Running tests" })] });
  const state = li(30).querySelector(".queue-state")!;
  expect(state.textContent).toBe("Compacting…");
  expect(state.querySelector(".spinner")).toBeTruthy();
});

test("a working row not compacting shows its state alone", () => {
  show({ items: [item({ id: 31, state: "working", agent_working: true, step: "Running tests" })] });
  expect(li(31).querySelector(".queue-state")).toBeNull();
  expect(li(31).querySelector(".spinner")).toBeNull();
});

test("a queued row waiting for running items says which", () => {
  const w1 = item({ id: 1, state: "working", description: "One" });
  const w2 = item({ id: 2, state: "working", text: "Two\nrest" });
  const done = item({ id: 3, state: "checks" });
  const q = item({ id: 4, overlaps: [1, 2, 3] });
  const free = item({ id: 5, overlaps: [3] });
  show({ items: [w1, w2, done, q, free] });
  const blocked = li(4).querySelector<HTMLElement>(".queue-blocked")!;
  expect(blocked.title).toBe("Waiting for 1: One; 2: Two");
  expect(blocked.getAttribute("aria-label")).toBe("Waiting for 1: One; 2: Two");
  expect(blocked.getAttribute("role")).toBe("img");
  expect(blocked.querySelector(".sad-panda")).not.toBeNull();
  expect(li(5).querySelector(".queue-blocked")).toBeNull();
});

test("a hold row has a brief button and no menus and is not movable", () => {
  const { p } = show({ items: [item({ id: 6, state: "hold", text: "" })] });
  const row = li(6);
  expect(row.className).toBe("queue-item hold");
  expect(row.dataset.movable).toBeUndefined();
  expect(row.querySelector(".queue-state")!.textContent).toBe("Changing");
  expect(within(row).queryByRole("combobox")).toBeNull();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(6, true);
  expect(btn("T6 Images only", row)).toBeTruthy();
});
