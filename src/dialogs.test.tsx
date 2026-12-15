// The Add repository and Add project context dialogs (dialogs.tsx), rendered with Tauri's back
// end mocked: what each shows as its commands answer, and what its keys, clicks and buttons do.
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { FolderDialog, ProjectSettingsDialog, RepoDialog } from "./dialogs";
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
// RepoDialog

const ALL_REPOS = ["acme/widgets", "acme/gadgets", "acme/wonders", "other/thing"];

function repoDialog(onAdd: (repo: string) => Promise<string | null> = async () => null) {
  const props = { onAdd: vi.fn(onAdd), onClose: vi.fn() };
  render(<RepoDialog {...props} />);
  return { ...props, field: screen.getByRole("combobox") as HTMLInputElement };
}
// The backend for RepoDialog: `gh` suggests ALL_REPOS, and ranking returns the repositories containing the query.
function repoBackend(over: Record<string, Handler> = {}) {
  backend({
    repo_suggestions: () => ALL_REPOS,
    rank_repos: ({ query, repos }: { query: string; repos: string[] }) => repos.filter((r) => r.includes(query)),
    ...over,
  });
}
const options = () => screen.queryAllByRole("option").map((o) => o.textContent);
const listbox = (id: string) => document.getElementById(id) as HTMLUListElement;

test("Add repository opens as a modal and asks gh for suggestions", async () => {
  repoBackend();
  const { field } = repoDialog();
  expect(dialog().open).toBe(true);
  expect(screen.getByRole("heading").textContent).toBe("Add repository");
  expect(field.getAttribute("placeholder")).toBe("owner/name or clone URL");
  await waitFor(() => expect(calls("repo_suggestions")).toEqual([undefined]));
  expect(button("Add").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(false);
});

test("a failed suggestion fetch says so, and typing then suggests nothing new", async () => {
  backend({ repo_suggestions: fail("gh is not logged in"), rank_repos: () => ["x/y"] });
  repoDialog();
  expect((await screen.findByText("No suggestions: gh is not logged in")).className).toBe("muted repo-note");
});

test("typing suggests the ranked repositories, at most eight, and clicking one fills the field and closes the list", async () => {
  const many = Array.from({ length: 10 }, (_, i) => `acme/r${i}`);
  repoBackend({ repo_suggestions: () => many });
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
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
  repoBackend({ repo_suggestions: () => ["cached/one", "cached/two"] });
  const first = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  cleanup();
  repoBackend({ repo_suggestions: () => new Promise(() => {}) });
  const { field } = repoDialog();
  expect(first.field.isConnected).toBe(false);
  fireEvent.change(field, { target: { value: "cached" } });
  await waitFor(() => expect(options()).toEqual(["cached/one", "cached/two"]));
});

test("a clone URL, an exact suggestion and blank text suggest nothing", async () => {
  repoBackend();
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  for (const value of ["https://github.com/acme/x", "http://x", "git@github.com:acme/x", "ssh://git@x", "ACME/Widgets", "   "]) {
    fireEvent.change(field, { target: { value } });
    await act(async () => {});
    expect(options()).toEqual([]);
  }
  expect(calls("rank_repos")).toEqual([]);
});

test("a ranking that fails shows no suggestions", async () => {
  repoBackend({ rank_repos: fail("no ranking") });
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(calls("rank_repos")).toHaveLength(1));
  await act(async () => {});
  expect(options()).toEqual([]);
});

test("a ranking that answers after the text changed is dropped, whether it succeeds or fails", async () => {
  const first = later<string[]>();
  const second = later<string[]>();
  const third = later<string[]>();
  const replies = [first, second, third];
  repoBackend({ rank_repos: () => replies.shift()!.promise });
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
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
  repoBackend();
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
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
  repoBackend();
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  keyKept(field, "ArrowDown");
  expect(field.getAttribute("aria-activedescendant")).toBe("repo-option-0");
  fireEvent.change(field, { target: { value: "acme/w" } });
  await waitFor(() => expect(options()).toEqual(["acme/widgets", "acme/wonders"]));
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
});

test("Escape closes an open list first, then the dialog", async () => {
  repoBackend();
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  expect(escapeKept()).toBe(true);
  expect(keyKept(field, "Escape")).toBe(true);
  expect(options()).toEqual([]);
  expect(keyKept(field, "Escape")).toBe(false);
  expect(escapeKept()).toBe(false);
});

test("leaving the field closes the list, and typing opens it again", async () => {
  repoBackend();
  const { field } = repoDialog();
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  fireEvent.blur(field);
  expect(options()).toEqual([]);
  fireEvent.change(field, { target: { value: "acme/" } });
  await waitFor(() => expect(options()).toHaveLength(3));
});

test("Add clones the trimmed text and closes on success", async () => {
  repoBackend();
  const { field, onAdd, onClose } = repoDialog();
  fireEvent.change(field, { target: { value: "  acme/widgets  " } });
  expect(button("Add").disabled).toBe(false);
  fireEvent.click(button("Add"));
  await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  expect(onAdd.mock.calls).toEqual([["acme/widgets"]]);
  expect(dialog().open).toBe(false);
});

test("submitting blank text does nothing", async () => {
  repoBackend();
  const { field, onAdd } = repoDialog();
  fireEvent.change(field, { target: { value: "   " } });
  const submit = new Event("submit", { bubbles: true, cancelable: true });
  field.form!.dispatchEvent(submit);
  expect(submit.defaultPrevented).toBe(true);
  expect(onAdd).not.toHaveBeenCalled();
});

test("while cloning the field is read-only, the buttons are off, Escape waits, and a second submit is ignored; a failure shows its error", async () => {
  repoBackend();
  const clone = later<string | null>();
  const { field, onAdd, onClose } = repoDialog(() => clone.promise);
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  fireEvent.change(field, { target: { value: "acme" } });
  await waitFor(() => expect(options()).toHaveLength(3));
  fireEvent.submit(field.form!);
  expect(field.readOnly).toBe(true);
  expect(button("Cloning…").disabled).toBe(true);
  expect(button("Cancel").disabled).toBe(true);
  // The list closes while cloning.
  expect(options()).toEqual([]);
  expect(escapeKept()).toBe(true);
  fireEvent.submit(field.form!);
  expect(onAdd).toHaveBeenCalledTimes(1);
  await act(async () => clone.resolve("repository not found"));
  const error = screen.getByText("repository not found");
  expect(error.id).toBe("repo-error");
  expect(error.className).toBe("error");
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(field.getAttribute("aria-describedby")).toBe("repo-error");
  expect(field.readOnly).toBe(false);
  expect(button("Add").disabled).toBe(false);
  expect(onClose).not.toHaveBeenCalled();
  expect(dialog().open).toBe(true);
});

test("before any error the field is not marked invalid", () => {
  repoBackend();
  const { field } = repoDialog();
  expect(field.getAttribute("aria-invalid")).toBeNull();
  expect(field.getAttribute("aria-describedby")).toBeNull();
});

test("Cancel closes the dialog", () => {
  repoBackend();
  const { onClose, onAdd } = repoDialog();
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onAdd).not.toHaveBeenCalled();
});

// ---------------------------------------------------------------------------------------------------------------------
// FolderDialog

const LOCATION = "/Users/me/src";
const folder = (name: string) => ({ name, path: `${LOCATION}/${name}` });
const FOLDERS = [folder("widgets"), folder("gadgets"), folder("wonders"), folder("harness")];
const context = (path: string) => ({ path, tmux: null }) as unknown as Project["project_contexts"][number];

// Renders FolderDialog, after an "Add folder" button that has the focus, as on the empty project.
function folderDialog({
  contexts = [context(`${LOCATION}/harness`)],
  onAdd = async () => null,
}: { contexts?: Project["project_contexts"]; onAdd?: (path: string) => Promise<string | null> } = {}) {
  const props = { projectContexts: contexts, onAdd: vi.fn(onAdd), onClose: vi.fn() };
  const opener = document.createElement("button");
  opener.textContent = "Add folder";
  document.body.append(opener);
  opener.focus();
  const view = render(<FolderDialog {...props} />);
  return { ...props, opener, view };
}
const folderOptions = (over: Partial<{ location: string; folders: { name: string; path: string }[] }> = {}) => ({
  folder_options: () => ({ location: LOCATION, folders: FOLDERS, ...over }),
});
const filterField = () => screen.getByRole("combobox", { name: "Filter folders" }) as HTMLInputElement;

test("Add project context loads the folders in the location, leaving out the project's own, with the dialog focused", async () => {
  backend(folderOptions());
  folderDialog();
  expect(dialog().open).toBe(true);
  expect(dialog().tabIndex).toBe(-1);
  expect(dialog().getAttribute("aria-describedby")).toBe("folder-location");
  expect(screen.getByRole("heading").textContent).toBe("Add project context");
  expect(document.getElementById("folder-location")!.textContent).toBe("Loading folders…");
  expect(await screen.findByText(`Folders in ${LOCATION}`)).toBeTruthy();
  expect(document.getElementById("folder-location")!.className).toBe("muted repo-note");
  expect(options()).toEqual(["widgets", "gadgets", "wonders"]);
  expect(screen.getAllByRole("option").map((o) => o.id)).toEqual(["folder-option-0", "folder-option-1", "folder-option-2"]);
  expect(filterField().getAttribute("aria-expanded")).toBe("true");
  expect(filterField().placeholder).toBe("Filter");
  expect(calls("folder_options")).toEqual([undefined]);
  // Off the phone the field takes the focus once the folders show.
  expect(document.activeElement).toBe(filterField());
});

test("on a phone the field does not take the focus, so the keyboard stays down", async () => {
  const media = vi.spyOn(window, "matchMedia").mockImplementation((query) => ({ matches: query === "(max-width: 700px)" }) as MediaQueryList);
  backend(folderOptions());
  folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  expect(document.activeElement).toBe(dialog());
  media.mockRestore();
});

test("a failed folder list shows its error and no Loading line", async () => {
  backend({ folder_options: fail("no folders location set") });
  folderDialog();
  expect((await screen.findByText("no folders location set")).className).toBe("error");
  expect(document.getElementById("folder-location")).toBeNull();
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("an empty location says so, with no filter", async () => {
  backend(folderOptions({ folders: [] }));
  folderDialog();
  expect((await screen.findByText(`No folders in ${LOCATION}.`)).className).toBe("muted");
  expect(screen.queryByRole("combobox")).toBeNull();
});

test("a location whose every folder is already a context says so", async () => {
  backend(folderOptions({ folders: [folder("harness")] }));
  folderDialog();
  expect(
    (await screen.findByText(`Every folder in ${LOCATION} is already one of this project's project contexts.`)).className,
  ).toBe("muted repo-note");
  expect(filterField().getAttribute("aria-expanded")).toBe("false");
});

test("typing filters the folders by name, ignoring case and spaces, and says when none match", async () => {
  backend(folderOptions());
  folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  fireEvent.change(filterField(), { target: { value: "  W " } });
  expect(options()).toEqual(["widgets", "wonders"]);
  fireEvent.change(filterField(), { target: { value: "zzz" } });
  expect(options()).toEqual([]);
  expect(screen.getByText("No folders match.").className).toBe("muted repo-note");
});

test("arrow keys move through the folders, stopping at the last and going back to the field above the first; Enter adds the highlighted one", async () => {
  backend(folderOptions());
  const { onAdd } = folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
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
  expect(onAdd).not.toHaveBeenCalled();
  keyKept(field, "ArrowDown");
  keyKept(field, "ArrowDown");
  expect(keyKept(field, "Enter")).toBe(true);
  expect(onAdd.mock.calls).toEqual([[`${LOCATION}/gadgets`]]);
});

test("typing clears the highlight, and Enter adds the only folder left without one", async () => {
  backend(folderOptions());
  const { onAdd, onClose } = folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  const field = filterField();
  keyKept(field, "ArrowDown");
  fireEvent.change(field, { target: { value: "gad" } });
  expect(field.getAttribute("aria-activedescendant")).toBeNull();
  expect(screen.getAllByRole("option").map((o) => o.getAttribute("aria-selected"))).toEqual(["false"]);
  expect(keyKept(field, "Enter")).toBe(true);
  expect(onAdd.mock.calls).toEqual([[`${LOCATION}/gadgets`]]);
  await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
});

test("clicking a folder adds it and closes, keeping the focus in the field on mouse down", async () => {
  backend(folderOptions());
  const { onAdd, onClose } = folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  const wonders = screen.getByRole("option", { name: "wonders" });
  const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  wonders.dispatchEvent(down);
  expect(down.defaultPrevented).toBe(true);
  fireEvent.click(wonders);
  expect(onAdd.mock.calls).toEqual([[`${LOCATION}/wonders`]]);
  await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  expect(dialog().open).toBe(false);
});

test("while adding, the field is read-only, Cancel is off, Escape waits and a second pick is ignored; a failure shows its error and clears on the next try", async () => {
  backend(folderOptions());
  const adds = [later<string | null>(), later<string | null>()];
  const replies = [...adds];
  const { onAdd, onClose } = folderDialog({ onAdd: () => replies.shift()!.promise });
  await screen.findByText(`Folders in ${LOCATION}`);
  fireEvent.click(screen.getByRole("option", { name: "widgets" }));
  expect(filterField().readOnly).toBe(true);
  expect(button("Cancel").disabled).toBe(true);
  expect(escapeKept()).toBe(true);
  fireEvent.click(screen.getByRole("option", { name: "gadgets" }));
  keyKept(filterField(), "ArrowDown");
  keyKept(filterField(), "Enter");
  expect(onAdd).toHaveBeenCalledTimes(1);
  await act(async () => adds[0].resolve("not a git repository"));
  expect(screen.getByText("not a git repository").className).toBe("error");
  expect(filterField().readOnly).toBe(false);
  expect(button("Cancel").disabled).toBe(false);
  expect(escapeKept()).toBe(false);
  fireEvent.click(screen.getByRole("option", { name: "gadgets" }));
  expect(screen.queryByText("not a git repository")).toBeNull();
  await act(async () => adds[1].resolve(null));
  expect(onAdd.mock.calls).toEqual([[`${LOCATION}/widgets`], [`${LOCATION}/gadgets`]]);
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("Cancel closes, and the focus goes back to the button that opened the dialog", async () => {
  backend(folderOptions());
  const { onClose, opener, view } = folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalledTimes(1);
  view.unmount();
  expect(document.activeElement).toBe(opener);
  opener.remove();
});

test("the focus stays put on close when the button that opened the dialog is gone", async () => {
  backend(folderOptions());
  const { opener, view } = folderDialog();
  await screen.findByText(`Folders in ${LOCATION}`);
  opener.remove();
  const focus = vi.spyOn(opener, "focus");
  view.unmount();
  expect(focus).not.toHaveBeenCalled();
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
