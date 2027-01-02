import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { googleAnswers } from "../mock/google";
import { button, contextsBackend, contextsDialog, options, staged, tab } from "./dialogs.helpers";

// Opens the dialog on its Google Drive tab, for a user Google is available to.
async function driveTab(over: Parameters<typeof contextsBackend>[0] = {}) {
  contextsBackend({ messaging_enabled: () => true, ...googleAnswers(() => true), ...over });
  const d = contextsDialog();
  fireEvent.click(await screen.findByRole("tab", { name: "Google Drive" }));
  await act(async () => {});
  return d;
}
const field = () => screen.getByRole("combobox", { name: "Search Google Drive" });

test("the files picked from a search go on the list with their kind, and are added without a Dependabot choice", async () => {
  const { onAdd } = await driveTab();
  fireEvent.change(field(), { target: { value: "launch" } });
  await waitFor(() => expect(options()).toHaveLength(4));
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  fireEvent.keyDown(field(), { key: "Enter" });
  fireEvent.click(screen.getByRole("option", { name: /Launch assets/ }));
  expect(staged()).toEqual(["Launch plan (Slides)", "Launch assets (Folder)"]);
  expect(options()).toHaveLength(2);
  expect(screen.queryByRole("checkbox")).toBeNull();
  await act(async () => void fireEvent.click(button("Add to project")));
  expect(onAdd.mock.calls[0][0]).toEqual([
    { kind: "drive", value: "launch-plan", driveItem: { name: "Launch plan", kind: "slides" } },
    { kind: "drive", value: "launch-assets", driveItem: { name: "Launch assets", kind: "folder" } },
  ]);
});

test("Enter takes the one file a pasted link finds", async () => {
  await driveTab();
  fireEvent.change(field(), { target: { value: "https://drive.google.com/open?id=brief" } });
  await waitFor(() => expect(options()).toHaveLength(1));
  fireEvent.keyDown(field(), { key: "Enter" });
  expect(staged()).toEqual(["Recipe app brief (Doc)"]);
});

test("Connect signs in to Google, then lists the files opened last", async () => {
  await driveTab({ google_status: () => ({ email: null }) });
  expect(screen.getByText("Google is not connected.")).toBeTruthy();
  await act(async () => void fireEvent.click(button("Connect")));
  await waitFor(() => expect(options()).toHaveLength(5));
});

test("the arrow keys go round the three tabs, and without Google there are two", async () => {
  await driveTab();
  fireEvent.keyDown(tab("Google Drive"), { key: "ArrowRight" });
  expect(tab("Repo").getAttribute("aria-selected")).toBe("true");
  fireEvent.keyDown(tab("Repo"), { key: "ArrowLeft" });
  expect(tab("Google Drive").getAttribute("aria-selected")).toBe("true");
  document.body.replaceChildren();
  contextsBackend({ messaging_enabled: () => false });
  contextsDialog();
  await act(async () => {});
  expect(screen.queryByRole("tab", { name: "Google Drive" })).toBeNull();
});

test("pressing a file keeps the cursor in the search field", async () => {
  await driveTab();
  await waitFor(() => expect(options()).toHaveLength(5));
  // False: the press was stopped from moving the focus.
  expect(fireEvent.mouseDown(screen.getByRole("option", { name: /Launch plan/ }))).toBe(false);
});
