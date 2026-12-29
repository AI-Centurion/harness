import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { type ContextProgress } from "../dialogs";
import { button, dialog, escapeKept, LOCATION, addAll, contextsBackend, options, filterField, tab, staged, repoTab, stageRepo } from "./dialogs.helpers";

test("Add to project adds the whole list in order, showing each item's progress, then closes", async () => {
  contextsBackend();
  const progress: { report?: ContextProgress; done?: () => void } = {};
  const { onAdd, onClose } = await repoTab({
    onAdd: (_items, onProgress) => new Promise<void>((done) => Object.assign(progress, { report: onProgress, done })),
  });
  stageRepo("acme/widgets");
  fireEvent.click(tab("Folder"));
  fireEvent.click(screen.getByRole("option", { name: "widgets" }));
  fireEvent.click(screen.getByRole("option", { name: "gadgets" }));
  fireEvent.click(screen.getByRole("checkbox", { name: "Show Dependabot pull requests from widgets" }));
  fireEvent.click(button("Add to project"));
  expect(onAdd.mock.calls[0][0]).toEqual([
    { kind: "repo", value: "acme/widgets", dependabot: true },
    { kind: "folder", value: `${LOCATION}/widgets`, dependabot: false },
    { kind: "folder", value: `${LOCATION}/gadgets`, dependabot: true },
  ]);
  expect(staged()).toEqual(["acme/widgets (Cloning…)", "widgets (Folder)", "gadgets (Folder)"]);
  expect(button("Adding…").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(true);
  expect(button("Choose folder…").disabled).toBe(true);
  expect(button("Remove widgets from the list").disabled).toBe(true);
  expect(filterField().readOnly).toBe(true);
  expect(escapeKept()).toBe(true);
  // Nothing more goes on the list while adding.
  fireEvent.click(screen.getByRole("option", { name: "wonders" }));
  expect(staged()).toHaveLength(3);
  act(() => progress.report!(0, null));
  expect(staged()).toEqual(["acme/widgets (Added)", "widgets (Adding…)", "gadgets (Folder)"]);
  act(() => progress.report!(1, null));
  act(() => progress.report!(2, null));
  expect(onClose).not.toHaveBeenCalled();
  await act(async () => progress.done!());
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(dialog().open).toBe(false);
});

test("while adding, the repository field is read-only and a typed repository does not go on the list", async () => {
  contextsBackend();
  const { field } = await repoTab({ onAdd: () => new Promise(() => {}) });
  stageRepo("acme/widgets");
  fireEvent.click(button("Add to project"));
  expect(field.readOnly).toBe(true);
  fireEvent.change(field, { target: { value: "acme/gadgets" } });
  fireEvent.submit(field.form!);
  expect(staged()).toEqual(["acme/widgets (Cloning…)"]);
});

test("submitting the repository field with only spaces puts nothing on the list", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "   " } });
  fireEvent.submit(field.form!);
  expect(staged()).toEqual([]);
});

test("a failure keeps the dialog open with only the failed items, each showing its error, and the list can be sent again", async () => {
  contextsBackend();
  const { onAdd, onClose } = await repoTab({
    onAdd: async (items, onProgress) => items.forEach((item, i) => onProgress(i, item.value.includes("gadgets") || item.value === "acme/nope" ? `could not add ${item.value}` : null)),
  });
  stageRepo("acme/widgets");
  stageRepo("acme/nope");
  fireEvent.click(tab("Folder"));
  fireEvent.click(screen.getByRole("option", { name: "gadgets" }));
  await act(async () => fireEvent.click(button("Add to project")));
  expect(onClose).not.toHaveBeenCalled();
  expect(dialog().open).toBe(true);
  expect(staged()).toEqual(["acme/nope (Repo)", "gadgets (Folder)"]);
  const error = screen.getByText("could not add acme/nope");
  expect(error.className).toBe("error");
  expect(button("Remove acme/nope from the list").getAttribute("aria-describedby")).toBe(error.id);
  expect(error.closest("li")!.querySelector(".staged-name")!.textContent).toBe("acme/nope");
  expect(screen.getByText(`could not add ${LOCATION}/gadgets`)).toBeTruthy();
  expect(button("Add to project").disabled).toBe(false);
  expect(button("Cancel").disabled).toBe(false);
  expect(escapeKept()).toBe(false);
  // The failed folder is still on the list, so it stays out of the folders.
  expect(options()).toEqual(["widgets", "wonders"]);
  fireEvent.click(button("Remove acme/nope from the list"));
  onAdd.mockImplementation(addAll);
  fireEvent.click(screen.getByRole("checkbox", { name: "Show Dependabot pull requests from gadgets" }));
  await act(async () => fireEvent.click(button("Add to project")));
  expect(onAdd.mock.calls[1][0]).toEqual([{ kind: "folder", value: `${LOCATION}/gadgets`, dependabot: false }]);
  expect(onClose).toHaveBeenCalledTimes(1);
});

// ---------------------------------------------------------------------------------------------------------------------
// ProjectSettingsDialog
