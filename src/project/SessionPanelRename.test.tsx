import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, worker, panel, settle, queued } from "./SessionPanel.helpers";

const rowButton = (label: string) => screen.getByText(label).closest("button")!;

const renameByDoubleClick = (label: string) => fireEvent.doubleClick(rowButton(label));

const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Conversation name" });

test("Double-clicking a conversation's row opens its name field, and a worker's row does not", async () => {
  panel({ workers: [worker(1, { state: "talking" }), worker(2)] });
  await settle();
  expect(screen.queryByRole("button", { name: /^Rename the conversation/ })).toBeNull();
  renameByDoubleClick("Worker 2");
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
  renameByDoubleClick("Worker 1");
  expect(nameField().value).toBe("Worker 1");
});

test("Double-clicking a conversation's row does nothing without a way to rename", async () => {
  panel({ workers: [worker(1, { state: "talking" })], noRename: true });
  await settle();
  renameByDoubleClick("Worker 1");
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
});

test("Rename names a conversation in place, its row shows the new name, and focus goes back to the row", async () => {
  let title = "item 1";
  backend({
    list_all_queue: () => [queued(1, { state: "talking", description: title })],
    rename_queue_item: ({ name }: { name: string }) => void (title = name),
  });
  panel({ queue: true });
  await screen.findByText("item 1");
  renameByDoubleClick("item 1");
  expect(nameField().value).toBe("item 1");
  expect(document.activeElement).toBe(nameField());
  fireEvent.change(nameField(), { target: { value: "  Daily check " } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(calls("rename_queue_item")).toEqual([{ id: 1, name: "Daily check" }]);
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
  expect(screen.getByText("Daily check")).toBeTruthy();
  expect(document.activeElement).toBe(rowButton("Daily check"));
});

test("Rename that fails keeps the field open with the error and the old name on the row", async () => {
  backend({
    list_all_queue: () => [queued(1, { state: "talking" })],
    rename_queue_item: () => Promise.reject("This item is no longer in the queue."),
  });
  panel({ queue: true });
  await screen.findByText("item 1");
  renameByDoubleClick("item 1");
  fireEvent.change(nameField(), { target: { value: "Daily check" } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(nameField().value).toBe("Daily check");
  expect(screen.getByText("This item is no longer in the queue.")).toBeTruthy();
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(screen.getByText("item 1")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("");
});

test("Escape in the conversation's name field closes it without renaming", async () => {
  const { onRenameWorker } = panel({ workers: [worker(1, { state: "talking" })] });
  await settle();
  renameByDoubleClick("Worker 1");
  fireEvent.change(nameField(), { target: { value: "Other" } });
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(onRenameWorker).not.toHaveBeenCalled();
  expect(screen.getByText("Worker 1")).toBeTruthy();
});

test("Enter in the conversation's name field passes the typed name to the rename", async () => {
  const { onRenameWorker } = panel({ workers: [worker(1, { state: "talking" })] });
  await settle();
  renameByDoubleClick("Worker 1");
  fireEvent.change(nameField(), { target: { value: " Daily check " } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(onRenameWorker.mock.calls.map(([w, name]) => [w.id, name])).toEqual([[1, " Daily check "]]);
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
});
