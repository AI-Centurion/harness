import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { calls, fail, button, dialog, keyKept, LOCATION, folder, contextsDialog, contextsBackend, folderOptions, options, repoField, filterField, tab, staged, repoTab, folderTab, stageRepo } from "./dialogs.helpers";

test("the tabs switch between Repo and Folder by click and by Left and Right, keeping the typed repository and the list", async () => {
  contextsBackend();
  await repoTab();
  fireEvent.change(repoField(), { target: { value: "acme/half" } });
  stageRepo("acme/widgets");
  fireEvent.click(tab("Folder"));
  expect(tab("Folder").getAttribute("aria-selected")).toBe("true");
  expect(tab("Repo").getAttribute("aria-selected")).toBe("false");
  expect(screen.getByRole("tabpanel").getAttribute("aria-labelledby")).toBe("contexts-tab-folder");
  expect(screen.queryByRole("combobox", { name: "Repository" })).toBeNull();
  expect(options()).toEqual(["widgets", "gadgets", "wonders"]);
  expect(staged()).toEqual(["acme/widgets (Repo)"]);
  expect(keyKept(tab("Folder"), "ArrowLeft")).toBe(true);
  expect(tab("Repo").getAttribute("aria-selected")).toBe("true");
  expect(document.activeElement).toBe(tab("Repo"));
  expect(repoField().value).toBe("");
  expect(keyKept(tab("Repo"), "ArrowRight")).toBe(true);
  expect(document.activeElement).toBe(tab("Folder"));
  expect(keyKept(tab("Folder"), "Enter")).toBe(false);
  expect(tab("Folder").getAttribute("aria-selected")).toBe("true");
});

test("the Folder tab loads the folders in the location, leaving out the project's own, with the filter focused", async () => {
  contextsBackend(folderOptions());
  contextsDialog({ tab: "folder" });
  expect(tab("Folder").getAttribute("aria-selected")).toBe("true");
  expect(document.getElementById("folder-location")!.textContent).toBe("Loading folders…");
  expect(await screen.findByText(`Folders in ${LOCATION}`)).toBeTruthy();
  expect(document.getElementById("folder-location")!.className).toBe("muted repo-note");
  expect(options()).toEqual(["widgets", "gadgets", "wonders"]);
  expect(screen.getAllByRole("option").map((o) => o.id)).toEqual(["folder-option-0", "folder-option-1", "folder-option-2"]);
  expect(filterField().getAttribute("aria-expanded")).toBe("true");
  expect(filterField().placeholder).toBe("Filter");
  expect(document.activeElement).toBe(filterField());
});

test("on a phone no field takes the focus, so the keyboard stays down", async () => {
  const media = vi.spyOn(window, "matchMedia").mockImplementation((query) => ({ matches: query === "(max-width: 700px)" }) as MediaQueryList);
  contextsBackend();
  await repoTab();
  expect(document.activeElement).toBe(dialog());
  fireEvent.click(tab("Folder"));
  expect(document.activeElement).not.toBe(filterField());
  media.mockRestore();
});

test("a failed folder list shows its error and no Loading line", async () => {
  contextsBackend({ folder_options: fail("no folders location set") });
  contextsDialog({ tab: "folder" });
  expect((await screen.findByText("no folders location set")).className).toBe("error");
  expect(document.getElementById("folder-location")).toBeNull();
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("an empty location says so, with no filter", async () => {
  contextsBackend(folderOptions({ folders: [] }));
  contextsDialog({ tab: "folder" });
  expect((await screen.findByText(`No folders in ${LOCATION}.`)).className).toBe("muted");
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("a location whose every folder is a context or on the list says so", async () => {
  contextsBackend(folderOptions({ folders: [folder("harness"), folder("widgets")] }));
  await folderTab();
  fireEvent.click(screen.getByRole("option", { name: "widgets" }));
  expect(
    screen.getByText(`Every folder in ${LOCATION} is in this project's context or on the list below.`).className,
  ).toBe("muted repo-note");
  expect(filterField().getAttribute("aria-expanded")).toBe("false");
});

test("typing filters the folders by name, ignoring case and spaces, and says when none match", async () => {
  contextsBackend();
  await folderTab();
  fireEvent.change(filterField(), { target: { value: "  W " } });
  expect(options()).toEqual(["widgets", "wonders"]);
  fireEvent.change(filterField(), { target: { value: "zzz" } });
  expect(options()).toEqual([]);
  expect(screen.getByText("No folders match.").className).toBe("muted repo-note");
});

test("arrow keys move through the folders, stopping at the last and going back to the field above the first; Enter lists the highlighted one", async () => {
  contextsBackend();
  await folderTab();
  const field = filterField();
  const selected = () => screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  // Enter with several folders and none highlighted does nothing.
  expect(keyKept(field, "Enter")).toBe(false);
  expect(keyKept(field, "ArrowDown")).toBe(true);
  expect(selected()).toEqual(["true", "false", "false"]);
  expect(field.getAttribute("aria-activedescendant")).toBe("folder-option-0");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("folder-option-2");
  expect(keyKept(field, "ArrowUp")).toBe(true);
  expect(field.getAttribute("aria-activedescendant")).toBe("folder-option-1");
  keyKept(field, "ArrowUp");
  keyKept(field, "ArrowUp");
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(keyKept(field, "a")).toBe(false);
  expect(staged()).toEqual([]);
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(keyKept(field, "Enter")).toBe(true);
  expect(staged()).toEqual(["gadgets (Folder)"]);
  expect(options()).toEqual(["widgets", "wonders"]);
});

test("typing clears the highlight, and Enter lists the only folder left without one", async () => {
  contextsBackend();
  await folderTab();
  const field = filterField();
  keyKept(field, "ArrowDown");
  fireEvent.change(field, { target: { value: "gad" } });
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"))).toEqual(["false"]);
  expect(keyKept(field, "Enter")).toBe(true);
  expect(staged()).toEqual(["gadgets (Folder)"]);
});

test("clicking a folder lists it, keeping the focus in the field on mouse down", async () => {
  contextsBackend();
  const { onAdd } = await folderTab();
  const wonders = screen.getByRole("option", { name: "wonders" });
  const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  wonders.dispatchEvent(down);
  expect(down.defaultPrevented).toBe(true);
  fireEvent.click(wonders);
  expect(staged()).toEqual(["wonders (Folder)"]);
  expect(screen.getByRole("list", { name: "To add" }).querySelector("li")!.title).toBe(`${LOCATION}/wonders`);
  expect(onAdd).not.toHaveBeenCalled();
  expect(dialog().open).toBe(true);
});

test("Choose folder… lists the folder picked on the Mac, ignores a cancelled pick and one already a context, and shows a failure", async () => {
  const picks: unknown[] = ["/elsewhere/proj", null, `${LOCATION}/harness`, "/elsewhere/proj", new Error("no window")];
  contextsBackend({
    pick_folder: () => {
      const p = picks.shift();
      if (p instanceof Error) throw p.message;
      return p;
    },
  });
  await folderTab();
  for (let i = 0; i < 4; i++) await act(async () => fireEvent.click(button("Choose folder…")));
  expect(calls("pick_folder")).toHaveLength(4);
  expect(staged()).toEqual(["proj (Folder)"]);
  await act(async () => fireEvent.click(button("Choose folder…")));
  expect(screen.getByText("no window").className).toBe("error");
  picks.push(null);
  await act(async () => fireEvent.click(button("Choose folder…")));
  expect(screen.queryByText("no window")).toBeNull();
});

test("the × takes an item off the list, and it shows again among the folders", async () => {
  contextsBackend();
  await folderTab();
  fireEvent.click(screen.getByRole("option", { name: "widgets" }));
  fireEvent.click(screen.getByRole("option", { name: "gadgets" }));
  expect(staged()).toEqual(["widgets (Folder)", "gadgets (Folder)"]);
  const remove = button("Remove widgets from the list");
  expect(remove.className).toBe("remove");
  expect(remove.getAttribute("aria-describedby")).toBeNull();
  fireEvent.click(remove);
  expect(staged()).toEqual(["gadgets (Folder)"]);
  expect(options()).toEqual(["widgets", "wonders"]);
  fireEvent.click(button("Remove gadgets from the list"));
  expect(screen.getByText("Nothing on the list yet.")).toBeTruthy();
  expect(button("Add to project").disabled).toBe(true);
});
