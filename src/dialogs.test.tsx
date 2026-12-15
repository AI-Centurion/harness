// The Add project context and project settings dialogs (dialogs.tsx), rendered with Tauri's back end mocked: what each
// shows as its commands answer, and what its keys, clicks and buttons do.
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { AddContextsDialog, type ContextProgress, type ContextTab, type ContextToAdd, ProjectSettingsDialog } from "./dialogs";
import { makeProject } from "./mock/fixtures";
import type { Project } from "./util";

type Handler = (args: any) => unknown;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const fail = (message: string) => () => {
  throw message;
};
// A promise the test settles by hand, for what shows while a command is still running.
function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
const dialog = () => document.querySelector("dialog") as HTMLDialogElement;
// Fires Escape's cancel event on the dialog and says whether the dialog kept it from closing.
function escapeKept() {
  const e = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), e);
  return e.defaultPrevented;
}
// Fires a key on `el` and says whether the handler kept the browser's own action from happening.
function keyKept(el: Element, key: string) {
  return !fireEvent.keyDown(el, { key });
}

beforeEach(() => {
  backend();
  // jsdom has no modal dialogs; close fires `close` as a browser does.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

// ---------------------------------------------------------------------------------------------------------------------
// AddContextsDialog

const ALL_REPOS = ["acme/widgets", "acme/gadgets", "acme/wonders", "other/thing"];
const LOCATION = "/Users/me/src";
const folder = (name: string) => ({ name, path: `${LOCATION}/${name}` });
const FOLDERS = [folder("widgets"), folder("gadgets"), folder("wonders"), folder("harness")];
const context = (path: string) => ({ path, tmux: null }) as unknown as Project["project_contexts"][number];

type OnAdd = (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>;
// Adds every item without an error.
const addAll: OnAdd = async (items, onProgress) => items.forEach((_, i) => onProgress(i, null));

// Renders AddContextsDialog for a project whose context is the harness folder, after an "Add folder" button that has the
// focus, as on the empty project.
function contextsDialog({
  contexts = [context(`${LOCATION}/harness`)],
  tab,
  onAdd = addAll,
}: { contexts?: Project["project_contexts"]; tab?: ContextTab; onAdd?: OnAdd } = {}) {
  const props = { projectContexts: contexts, tab, onAdd: vi.fn(onAdd), onClose: vi.fn() };
  const opener = document.createElement("button");
  opener.textContent = "Add folder";
  document.body.append(opener);
  opener.focus();
  const view = render(<AddContextsDialog {...props} />);
  return { ...props, opener, view };
}
// The back end: `gh` suggests ALL_REPOS, ranking returns the repositories containing the query, and the folders
// location holds FOLDERS.
function contextsBackend(over: Record<string, Handler> = {}) {
  backend({
    repo_suggestions: () => ALL_REPOS,
    rank_repos: ({ query, repos }: { query: string; repos: string[] }) => repos.filter((r) => r.includes(query)),
    folder_options: () => ({ location: LOCATION, folders: FOLDERS }),
    ...over,
  });
}
const folderOptions = (over: Partial<{ location: string; folders: { name: string; path: string }[] }> = {}) => ({
  folder_options: () => ({ location: LOCATION, folders: FOLDERS, ...over }),
});
const options = () => screen.queryAllByRole("option").map((o) => o.textContent);
const listbox = (id: string) => document.getElementById(id) as HTMLUListElement;
const repoField = () => screen.getByRole("combobox", { name: "Repository" }) as HTMLInputElement;
const filterField = () => screen.getByRole("combobox", { name: "Filter folders" }) as HTMLInputElement;
const tab = (name: string) => screen.getByRole("tab", { name }) as HTMLButtonElement;
// The list to add: each row's name and status.
const staged = () =>
  [...document.querySelectorAll(".staged li")].map((li) => `${li.querySelector(".staged-name")!.textContent} (${li.querySelector(".staged-status")!.textContent})`);
// Opens the dialog on the Repo tab, with the suggestions loaded.
async function repoTab(o: Parameters<typeof contextsDialog>[0] = {}) {
  const d = contextsDialog(o);
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  return { ...d, field: repoField() };
}
// Opens the dialog on the Folder tab, with the folders loaded.
async function folderTab(o: Parameters<typeof contextsDialog>[0] = {}) {
  const d = contextsDialog({ tab: "folder", ...o });
  await screen.findByText(`Folders in ${LOCATION}`);
  return d;
}
function stageRepo(name: string) {
  fireEvent.change(repoField(), { target: { value: name } });
  fireEvent.click(button("Add to list"));
}

test("Add project context opens as a modal on the Repo tab, with the field focused and an empty list", async () => {
  contextsBackend();
  const { field } = await repoTab();
  expect(dialog().open).toBe(true);
  expect(dialog().tabIndex).toBe(-1);
  expect(screen.getByRole("heading").textContent).toBe("Add project context");
  expect(screen.getByRole("tablist").getAttribute("aria-label")).toBe("Kind of context");
  expect(tab("Repo").getAttribute("aria-selected")).toBe("true");
  expect(tab("Repo").tabIndex).toBe(0);
  expect(tab("Folder").getAttribute("aria-selected")).toBe("false");
  expect(tab("Folder").tabIndex).toBe(-1);
  expect(screen.getByRole("tabpanel").getAttribute("aria-labelledby")).toBe("contexts-tab-repo");
  expect(field.placeholder).toBe("owner/name or clone URL");
  expect(document.activeElement).toBe(field);
  expect(screen.getByText("Nothing on the list yet.").className).toBe("muted staged-empty");
  expect(button("Add to list").disabled).toBe(true);
  expect(button("Add to project").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(false);
  expect(calls("folder_options")).toEqual([undefined]);
});

test("a failed suggestion fetch says so", async () => {
  contextsBackend({ repo_suggestions: fail("gh is not logged in"), rank_repos: () => ["x/y"] });
  contextsDialog();
  expect((await screen.findByText("No suggestions: gh is not logged in")).className).toBe("muted repo-note");
});

test("typing suggests the ranked repositories, at most eight, and clicking one fills the field and closes the list", async () => {
  const many = Array.from({ length: 10 }, (_, i) => `acme/r${i}`);
  contextsBackend({ repo_suggestions: () => many });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "  ACME  " } });
  await waitFor(() => expect(options()).toEqual(many.slice(0, 8)));
  expect(calls("rank_repos").at(-1)).toEqual({ query: "acme", repos: many });
  expect(field.getAttribute("aria-expanded")).toBe("true");
  expect(listbox("repo-options").hidden).toBe(false);
  const third = screen.getAllByRole("option")[2];
  expect(third.id).toBe("repo-option-2");
  expect(third.getAttribute("aria-selected")).toBe("false");
  const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  third.dispatchEvent(down);
  expect(down.defaultPrevented).toBe(true);
  fireEvent.click(third);
  expect(field.value).toBe("acme/r2");
  expect(options()).toEqual([]);
  expect(field.getAttribute("aria-expanded")).toBe("false");
  expect(listbox("repo-options").hidden).toBe(true);
});

test("the suggestions from an earlier open show at once on the next", async () => {
  contextsBackend({ repo_suggestions: () => ["cached/one", "cached/two"] });
  const first = await repoTab();
  cleanup();
  contextsBackend({ repo_suggestions: () => new Promise(() => {}) });
  contextsDialog();
  expect(first.field.isConnected).toBe(false);
  fireEvent.change(repoField(), { target: { value: "cached" } });
  await waitFor(() => expect(options()).toEqual(["cached/one", "cached/two"]));
});

test("a clone URL, an exact suggestion and blank text suggest nothing", async () => {
  contextsBackend();
  const { field } = await repoTab();
  for (const value of ["https://github.com/acme/x", "http://x", "git@github.com:acme/x", "ssh://git@x", "ACME/Widgets", "   "]) {
    fireEvent.change(field, { target: { value } });
    await act(async () => {});
    expect(options()).toEqual([]);
  }
  expect(calls("rank_repos")).toEqual([]);
});

test("a ranking that fails shows no suggestions", async () => {
  contextsBackend({ rank_repos: fail("no ranking") });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(1));
  await act(async () => {});
  expect(options()).toEqual([]);
});

test("a ranking that answers after the text changed is dropped, whether it succeeds or fails", async () => {
  const replies = [later<string[]>(), later<string[]>(), later<string[]>()];
  const [first, second, third] = replies;
  contextsBackend({ rank_repos: () => replies.shift()!.promise });
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "a" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "ac" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(2));
  fireEvent.change(field, { target: { value: "acm" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(3));
  await act(async () => {
    first.resolve(["stale/one"]);
    second.reject("stale failure");
    third.resolve(["acme/widgets"]);
  });
  expect(options()).toEqual(["acme/widgets"]);
});

test("arrow keys move through the suggestions, stopping at the last and going back to the text above the first", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toEqual(["acme/widgets", "acme/gadgets", "acme/wonders"]));
  const selected = () => screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(keyKept(field, "ArrowDown")).toBe(true);
  expect(selected()).toEqual(["true", "false", "false"]);
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-0");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-2");
  expect(keyKept(field, "ArrowUp")).toBe(true);
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-1");
  keyKept(field, "ArrowUp");
  keyKept(field, "ArrowUp");
  keyKept(field, "ArrowUp");
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(selected()).toEqual(["false", "false", "false"]);
  expect(keyKept(field, "a")).toBe(false);
  // Enter with nothing highlighted is left to submit the form.
  expect(keyKept(field, "Enter")).toBe(false);
  expect(options()).toEqual(["acme/widgets", "acme/gadgets", "acme/wonders"]);
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(keyKept(field, "Enter")).toBe(true);
  expect(field.value).toBe("acme/gadgets");
  expect(options()).toEqual([]);
});

test("typing again clears the highlight", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-0");
  fireEvent.change(field, { target: { value: "acme/w" } });
  await waitFor(() => expect(options()).toEqual(["acme/widgets", "acme/wonders"]));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
});

test("Escape closes an open list of suggestions first, then the dialog", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  expect(escapeKept()).toBe(true);
  expect(keyKept(field, "Escape")).toBe(true);
  expect(options()).toEqual([]);
  expect(keyKept(field, "Escape")).toBe(false);
  expect(escapeKept()).toBe(false);
});

test("leaving the field closes the list, and typing opens it again", async () => {
  contextsBackend();
  const { field } = await repoTab();
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  fireEvent.blur(field);
  expect(options()).toEqual([]);
  fireEvent.change(field, { target: { value: "acme/" } });
  await waitFor(() => expect(options()).toHaveLength(3));
});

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
  fireEvent.click(button("Add to project"));
  expect(onAdd.mock.calls[0][0]).toEqual([
    { kind: "repo", value: "acme/widgets" },
    { kind: "folder", value: `${LOCATION}/widgets` },
    { kind: "folder", value: `${LOCATION}/gadgets` },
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
  await act(async () => fireEvent.click(button("Add to project")));
  expect(onAdd.mock.calls[1][0]).toEqual([{ kind: "folder", value: `${LOCATION}/gadgets` }]);
  expect(onClose).toHaveBeenCalledTimes(1);
});

// ---------------------------------------------------------------------------------------------------------------------
// ProjectSettingsDialog

// The settings dialog for a project with two folders, its settings and accounts loaded.
async function settingsDialog(busy: boolean) {
  backend({ get_project_settings: () => ({ instructions: "" }), list_claude_accounts: () => [{ name: "work", kind: "claude" }, { name: "ds", kind: "deepseek" }] });
  const project = makeProject("p1", "Alpha", { project_contexts: [{ path: "/a", tmux_session: null }, { path: "/b", tmux_session: null }] });
  render(<ProjectSettingsDialog project={project} busy={busy} onAccount={vi.fn()} onDependabotPrs={vi.fn()} onClose={vi.fn()} />);
  await screen.findByRole("option", { name: "work" });
  return [screen.getByRole("combobox", { name: /^Account/ }), screen.getByRole("checkbox", { name: /Show Dependabot/ }), screen.getByRole("combobox", { name: /^a/ }), screen.getByRole("combobox", { name: /^b/ })] as HTMLInputElement[];
}

test("project settings: a DeepSeek account is offered as one for queue workers only", async () => {
  await settingsDialog(false);
  expect(screen.getByRole("option", { name: "ds (DeepSeek: queue workers only)" })).toBeTruthy();
});

test("project settings: the account and Dependabot controls are enabled once loaded", async () => {
  expect((await settingsDialog(false)).map((c) => c.disabled)).toEqual([false, false, false, false]);
});

test("project settings: while an account or Dependabot change saves, their controls are disabled", async () => {
  expect((await settingsDialog(true)).map((c) => c.disabled)).toEqual([true, true, true, true]);
});
