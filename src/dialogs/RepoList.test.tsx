import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { calls, button, contextsBackend, staged, repoTab, folderTab, stageRepo } from "./dialogs.helpers";

test("Add to list puts the trimmed repository on the list, empties the field and keeps the focus there; nothing is cloned", async () => {
  contextsBackend();
  const { field, onAdd } = await repoTab();
  fireEvent.change(field, { target: { value: "  acme/widgets  " } });
  expect(button("Add to list").disabled).toBe(false);
  fireEvent.click(button("Add to list"));
  expect(staged()).toEqual(["acme/widgets (Repo)"]);
  expect(screen.getByRole("list", { name: "To add" }).querySelector("li")!.title).toBe("acme/widgets");
  expect(field.value).toBe("");
  expect(document.activeElement).toBe(field);
  // Enter in the field does the same; the same repository is listed once.
  fireEvent.change(field, { target: { value: "acme/widgets" } });
  fireEvent.submit(field.form!);
  fireEvent.change(field, { target: { value: "other/thing" } });
  fireEvent.submit(field.form!);
  expect(staged()).toEqual(["acme/widgets (Repo)", "other/thing (Repo)"]);
  expect(button("Add to project").disabled).toBe(false);
  expect(onAdd).not.toHaveBeenCalled();
  expect(calls("clone_repo")).toEqual([]);
  expect(calls("add_project_context")).toEqual([]);
});

test("submitting blank text puts nothing on the list", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "   " } });
  const submit = new Event("submit", { bubbles: true, cancelable: true });
  field.form!.dispatchEvent(submit);
  expect(submit.defaultPrevented).toBe(true);
  expect(staged()).toEqual([]);
});

test("Cancel closes the dialog without adding anything, and the focus goes back to the button that opened it", async () => {
  contextsBackend();
  const { onClose, onAdd, opener, view } = await repoTab();
  stageRepo("acme/widgets");
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onAdd).not.toHaveBeenCalled();
  view.unmount();
  expect(document.activeElement).toBe(opener);
  opener.remove();
});

test("the focus stays put on close when the button that opened the dialog is gone", async () => {
  contextsBackend();
  const { opener, view } = await folderTab();
  opener.remove();
  const focus = vi.spyOn(opener, "focus");
  view.unmount();
  expect(focus).not.toHaveBeenCalled();
});
