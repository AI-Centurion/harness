import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { item, project, calls, later, settle, btn, brief } from "./queue.helpers";

test("Move to project lists the other live projects and moves the item to the one picked", async () => {
  const projects = [project("p", "This one"), project("q", "Other"), project("r", "Old", true), project("s", "Third")];
  const call = vi.fn(async (_cmd: string, args: Record<string, unknown>) => args.project === "q");
  const { p, rerender } = await brief({ projects, call });
  const menu = screen.getByRole("combobox", { name: "Move to project" }) as HTMLSelectElement;
  expect(menu.value).toBe("");
  expect([...menu.options].map((o) => [o.value, o.textContent, o.disabled])).toEqual([
    ["", "Move to project…", true],
    ["q", "Other", false],
    ["s", "Third", false],
  ]);
  await act(async () => fireEvent.change(menu, { target: { value: "s" } }));
  expect(call).toHaveBeenLastCalledWith("move_queue_item_to_project", { id: 7, project: "s" });
  expect(p.onMoved).not.toHaveBeenCalled();
  await act(async () => fireEvent.change(menu, { target: { value: "q" } }));
  expect(p.onMoved).toHaveBeenCalledTimes(1);
  await rerender({ item: item({ state: "hold" }) });
  expect(screen.getByRole("combobox", { name: "Move to project" })).toBeTruthy();
  await rerender({ item: item({ state: "proposed" }) });
  expect(screen.queryByRole("combobox", { name: "Move to project" })).toBeNull();
});

test("a held item's buttons, and Cancel clears the note and puts it back", async () => {
  const { p } = await brief({ item: item({ state: "hold" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Send to triage", "Do it now", "Archive", "Delete"]);
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  expect(box.id).toBe("brief-note");
  fireEvent.change(box, { target: { value: "Shorter" } });
  expect(btn("Send to triage").disabled).toBe(false);
  fireEvent.change(box, { target: { value: "   " } });
  expect(btn("Send to triage").disabled).toBe(true);
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.click(btn("Cancel"));
  expect(p.call).toHaveBeenLastCalledWith("unhold_queue_item", { id: 7 });
  expect(box.value).toBe("");
});

test("only Cmd or Ctrl with Enter sends the note, and not while composing", async () => {
  const { p } = await brief({ item: item({ state: "hold" }) });
  const box = screen.getByLabelText("What should change?");
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.keyDown(box, { key: "Enter" });
  fireEvent.keyDown(box, { key: "a", metaKey: true });
  fireEvent.keyDown(box, { key: "Enter", ctrlKey: true, isComposing: true });
  expect(calls("revise_queue_item")).toEqual([]);
  expect(p.call).not.toHaveBeenCalledWith("revise_queue_item", expect.anything());
  const enter = fireEvent.keyDown(box, { key: "Enter", ctrlKey: true });
  expect(enter).toBe(false);
  expect(p.call).toHaveBeenLastCalledWith("revise_queue_item", { id: 7, note: "Shorter" });
  await settle();
  expect((box as HTMLTextAreaElement).value).toBe("");
});

test("a note the back end refuses stays in the box", async () => {
  const call = vi.fn(async () => false);
  await brief({ item: item({ state: "hold" }), call });
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: " Shorter " } });
  await act(async () => fireEvent.click(btn("Send to triage")));
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 7, note: "Shorter" });
  expect(box.value).toBe(" Shorter ");
  expect(box.readOnly).toBe(false);
  expect(btn("Send to triage").disabled).toBe(false);
});

test("a note being sent is not sent twice", async () => {
  const sent = later<boolean>();
  const call = vi.fn(() => sent.promise);
  await brief({ item: item({ state: "hold" }), call });
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(box.readOnly).toBe(true);
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).toHaveBeenCalledTimes(1);
  await act(async () => sent.resolve(true));
  expect(box.readOnly).toBe(false);
});

test("a proposed item is added; failed and stopped items retry", async () => {
  const { p, rerender } = await brief({ item: item({ state: "proposed" }) });
  expect(btn("Add").className).toBe("primary");
  fireEvent.click(btn("Add"));
  expect(p.call).toHaveBeenLastCalledWith("confirm_queue_item", { id: 7 });
  await rerender({ item: item({ state: "failed" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Retry", "Archive", "Delete"]);
  fireEvent.click(btn("Retry"));
  expect(p.call).toHaveBeenLastCalledWith("retry_queue_item", { id: 7 });
  for (const state of ["work_failed", "stopped"] as const) {
    await rerender({ item: item({ state }) });
    fireEvent.click(btn("Retry"));
    expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 7 });
  }
  await rerender({ item: item({ state: "review" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Chat", "Archive", "Delete"]);
});

test("Archive and Delete call back", async () => {
  const { p } = await brief();
  fireEvent.click(btn("Archive"));
  expect(p.onArchive).toHaveBeenCalledTimes(1);
  expect(p.onDelete).not.toHaveBeenCalled();
  fireEvent.click(btn("Delete"));
  expect(p.onDelete).toHaveBeenCalledTimes(1);
});
