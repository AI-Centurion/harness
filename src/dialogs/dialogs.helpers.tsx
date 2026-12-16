import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, vi } from "vitest";
import { AddContextsDialog, type ContextProgress, type ContextTab, type ContextToAdd } from "../dialogs";
import type { Project } from "../util";

export type Handler = (args: any) => unknown;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
export let handlers: Record<string, Handler> = {};

export function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

export const fail = (message: string) => () => {
  throw message;
};

// A promise the test settles by hand, for what shows while a command is still running.
export function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

export const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

export const dialog = () => document.querySelector("dialog") as HTMLDialogElement;

// Fires Escape's cancel event on the dialog and says whether the dialog kept it from closing.
export function escapeKept() {
  const e = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), e);
  return e.defaultPrevented;
}

// Fires a key on `el` and says whether the handler kept the browser's own action from happening.
export function keyKept(el: Element, key: string) {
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

export const ALL_REPOS = ["acme/widgets", "acme/gadgets", "acme/wonders", "other/thing"];

export const LOCATION = "/Users/me/src";

export const folder = (name: string) => ({ name, path: `${LOCATION}/${name}` });

export const FOLDERS = [folder("widgets"), folder("gadgets"), folder("wonders"), folder("harness")];

export const context = (path: string) => ({ path, tmux: null }) as unknown as Project["project_contexts"][number];

export type OnAdd = (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>;

// Adds every item without an error.
export const addAll: OnAdd = async (items, onProgress) => items.forEach((_, i) => onProgress(i, null));

// Renders AddContextsDialog for a project whose context is the harness folder, after an "Add folder" button that has the
// focus, as on the empty project.
export function contextsDialog({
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
export function contextsBackend(over: Record<string, Handler> = {}) {
  backend({
    repo_suggestions: () => ALL_REPOS,
    rank_repos: ({ query, repos }: { query: string; repos: string[] }) => repos.filter((r) => r.includes(query)),
    folder_options: () => ({ location: LOCATION, folders: FOLDERS }),
    ...over,
  });
}

export const folderOptions = (over: Partial<{ location: string; folders: { name: string; path: string }[] }> = {}) => ({
  folder_options: () => ({ location: LOCATION, folders: FOLDERS, ...over }),
});

export const options = () => screen.queryAllByRole("option").map((o) => o.textContent);

export const listbox = (id: string) => document.getElementById(id) as HTMLUListElement;

export const repoField = () => screen.getByRole("combobox", { name: "Repository" }) as HTMLInputElement;

export const filterField = () => screen.getByRole("combobox", { name: "Filter folders" }) as HTMLInputElement;

export const tab = (name: string) => screen.getByRole("tab", { name }) as HTMLButtonElement;

// The list to add: each row's name and status.
export const staged = () =>
  [...document.querySelectorAll(".staged li")].map((li) => `${li.querySelector(".staged-name")!.textContent} (${li.querySelector(".staged-status")!.textContent})`);

// Opens the dialog on the Repo tab, with the suggestions loaded.
export async function repoTab(o: Parameters<typeof contextsDialog>[0] = {}) {
  const d = contextsDialog(o);
  await waitFor(() => expect(calls("repo_suggestions")).toHaveLength(1));
  return { ...d, field: repoField() };
}

// Opens the dialog on the Folder tab, with the folders loaded.
export async function folderTab(o: Parameters<typeof contextsDialog>[0] = {}) {
  const d = contextsDialog({ tab: "folder", ...o });
  await screen.findByText(`Folders in ${LOCATION}`);
  return d;
}

export function stageRepo(name: string) {
  fireEvent.change(repoField(), { target: { value: name } });
  fireEvent.click(button("Add to list"));
}
