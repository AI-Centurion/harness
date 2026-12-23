// The Important files + dialog: steps from the project's contexts into folders until a file is picked and added.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { FileDialog } from "../dialogs";
import type { DirEntry } from "../files";
import { makeProject } from "../mock/fixtures";
import { backend, button, calls, dialog, stubDialogs } from "../sharing.helpers";

stubDialogs();

const CONTEXTS = [
  { path: "/Users/me/app", tmux_session: null },
  { path: "/Users/me/docs", tmux_session: null },
];
const folder = (path: string): DirEntry => ({ name: path.split("/").pop()!, path, dir: true });
const file = (path: string): DirEntry => ({ name: path.split("/").pop()!, path, dir: false });

// The folders browse_files lists; a folder missing here answers with the error "no such folder".
const TREE: Record<string, DirEntry[]> = {
  "/Users/me/app": [folder("/Users/me/app/src"), file("/Users/me/app/README.md")],
  "/Users/me/app/src": [folder("/Users/me/app/src/lib"), file("/Users/me/app/src/main.ts")],
  "/Users/me/app/src/lib": [],
  "/Users/me/docs": [file("/Users/me/docs/plan.md")],
};

function browse(tree: Record<string, DirEntry[]> = TREE) {
  return ({ dir }: { dir: string }) => {
    if (dir in tree) return tree[dir];
    throw "no such folder";
  };
}

function fileDialog(onAdd: (path: string) => Promise<string | null> = async () => null, contexts = CONTEXTS) {
  const onClose = vi.fn();
  const add = vi.fn(onAdd);
  const view = render(<FileDialog project={makeProject("p1", "App", { project_contexts: contexts })} onAdd={add} onClose={onClose} />);
  return { onClose, onAdd: add, ...view };
}

const location = () => document.getElementById("file-location")!.textContent;
const list = () => screen.getByRole("list");
const names = () => Array.from(list().querySelectorAll("button")).map((b) => b.textContent);

async function open(name: string) {
  fireEvent.click(button(name));
  await waitFor(() => expect(screen.queryByText("Loading…")).toBeNull());
}

test("the dialog opens on the project's contexts, as folders, with focus on it and no Up button", () => {
  backend({ browse_files: browse() });
  fileDialog();
  expect(dialog().open).toBe(true);
  expect(document.activeElement).toBe(dialog());
  expect(screen.getByRole("heading").textContent).toBe("Add an important file");
  expect(location()).toBe("Project context");
  expect(list().getAttribute("aria-label")).toBe("Project context");
  expect(names()).toEqual(["app/", "docs/"]);
  expect(screen.queryByRole("button", { name: "Up" })).toBeNull();
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(calls("browse_files")).toEqual([]);
});

test("the dialog takes focus without joining the tab order", () => {
  fileDialog();
  expect(dialog().getAttribute("tabindex")).toBe("-1");
});

test("a context with an empty path shows an empty location rather than the list of contexts", () => {
  backend({ browse_files: browse({ "": [] }) });
  fileDialog(undefined, [{ path: "", tmux_session: null }]);
  fireEvent.click(screen.getByRole("list").querySelector("button")!);
  expect(location()).toBe("");
  expect(button("Up").disabled).toBe(false);
});

test("a project without contexts says it has no folders yet", () => {
  fileDialog(undefined, []);
  expect(screen.getByText("This project's context has no folders yet.").className).toBe("muted");
  expect(screen.queryByRole("list")).toBeNull();
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("a folder shows Loading… until browse_files answers, then its folders and files", async () => {
  let answer!: (e: DirEntry[]) => void;
  backend({ browse_files: () => new Promise<DirEntry[]>((resolve) => (answer = resolve)) });
  fileDialog();
  fireEvent.click(button("app/"));
  await waitFor(() => expect(screen.getByText("Loading…").className).toBe("muted"));
  expect(calls("browse_files")).toEqual([{ id: "p1", dir: "/Users/me/app" }]);
  expect(location()).toBe("/Users/me/app");
  expect(screen.queryByRole("list")).toBeNull();
  expect(button("Up").disabled).toBe(false);
  await act(async () => answer(TREE["/Users/me/app"]));
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(list().getAttribute("aria-label")).toBe("Files and folders");
  expect(names()).toEqual(["src/", "README.md"]);
});

test("an empty folder says there is nothing to show", async () => {
  backend({ browse_files: browse() });
  fileDialog();
  await open("app/");
  await open("src/");
  await open("lib/");
  expect(location()).toBe("/Users/me/app/src/lib");
  expect(screen.getByText("Nothing to show in this folder.").className).toBe("muted");
  expect(screen.queryByRole("list")).toBeNull();
});

test("a folder that cannot be read shows the error in place of Loading…", async () => {
  backend({ browse_files: browse({}) });
  fileDialog();
  fireEvent.click(button("docs/"));
  await waitFor(() => expect(screen.getByText("no such folder").className).toBe("error"));
  expect(screen.queryByText("Loading…")).toBeNull();
  expect(screen.queryByRole("list")).toBeNull();
});

test("Up steps to the parent folder, and up past a context back to the list of contexts", async () => {
  backend({ browse_files: browse() });
  fileDialog();
  await open("app/");
  await open("src/");
  await open("lib/");
  await open("Up");
  expect(location()).toBe("/Users/me/app/src");
  await open("Up");
  expect(location()).toBe("/Users/me/app");
  fireEvent.click(button("Up"));
  expect(location()).toBe("Project context");
  expect(names()).toEqual(["app/", "docs/"]);
  expect(screen.queryByRole("button", { name: "Up" })).toBeNull();
});

test("Up from a folder at the top of the disk goes to the root when the root is a context", async () => {
  backend({ browse_files: browse({ "/": [folder("/etc")], "/etc": [] }) });
  fileDialog(undefined, [{ path: "/", tmux_session: null }]);
  expect(names()).toEqual(["//"]);
  await open("//");
  await open("etc/");
  expect(location()).toBe("/etc");
  await open("Up");
  expect(location()).toBe("/");
  expect(names()).toEqual(["etc/"]);
});

test("Up does not step into a folder that only starts with a context's name", async () => {
  // Reached only through browse_files listing a folder outside the context.
  backend({ browse_files: browse({ "/Users/me/app": [folder("/Users/me/application/x")], "/Users/me/application/x": [] }) });
  fileDialog(undefined, [{ path: "/Users/me/app", tmux_session: null }]);
  await open("app/");
  await open("x/");
  fireEvent.click(button("Up"));
  expect(location()).toBe("Project context");
});

test("picking a file adds its path and closes the dialog", async () => {
  backend({ browse_files: browse() });
  const { onAdd, onClose } = fileDialog();
  await open("docs/");
  fireEvent.click(button("plan.md"));
  await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  expect(onAdd).toHaveBeenCalledTimes(1);
  expect(onAdd).toHaveBeenCalledWith("/Users/me/docs/plan.md");
  expect(dialog().open).toBe(false);
});

test("while a file is added every button is disabled and Escape cannot close the dialog", async () => {
  backend({ browse_files: browse() });
  let finish!: (err: string | null) => void;
  const { onClose } = fileDialog(() => new Promise<string | null>((resolve) => (finish = resolve)));
  await open("app/");
  fireEvent.click(button("README.md"));
  await waitFor(() => expect(button("Cancel").disabled).toBe(true));
  expect(button("Up").disabled).toBe(true);
  expect(button("src/").disabled).toBe(true);
  expect(button("README.md").disabled).toBe(true);
  const cancel = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), cancel);
  expect(cancel.defaultPrevented).toBe(true);
  await act(async () => finish(null));
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("a file added after the dialog has gone away finishes quietly", async () => {
  backend({ browse_files: browse() });
  let finish!: (err: string | null) => void;
  const { onClose, unmount } = fileDialog(() => new Promise<string | null>((resolve) => (finish = resolve)));
  await open("app/");
  fireEvent.click(button("README.md"));
  await waitFor(() => expect(button("Cancel").disabled).toBe(true));
  unmount();
  // Closing a dialog that is gone would throw, and Vitest fails the run on the unhandled rejection.
  await act(async () => finish(null));
  await new Promise((resolve) => setTimeout(resolve, 0));
  expect(onClose).not.toHaveBeenCalled();
});

test("Escape is let through while nothing is being added", () => {
  fileDialog();
  const cancel = new Event("cancel", { cancelable: true });
  fireEvent(dialog(), cancel);
  expect(cancel.defaultPrevented).toBe(false);
});

test("a second pick while a file is being added is ignored", async () => {
  backend({ browse_files: browse() });
  const { onAdd } = fileDialog(() => new Promise<string | null>(() => {}));
  await open("app/");
  const readme = button("README.md");
  fireEvent.click(readme);
  await waitFor(() => expect(readme.disabled).toBe(true));
  // A disabled button takes no clicks, so call its handler as a click that came in before the page updated would.
  const props = Object.entries(readme).find(([k]) => k.startsWith("__reactProps"))![1] as { onClick: () => void };
  await act(async () => props.onClick());
  expect(onAdd).toHaveBeenCalledTimes(1);
});

test("a file that cannot be added shows the error, keeps the dialog open, and frees the buttons", async () => {
  backend({ browse_files: browse() });
  const { onAdd, onClose } = fileDialog(async (path) => (path.endsWith("README.md") ? "Could not add README.md" : null));
  await open("app/");
  fireEvent.click(button("README.md"));
  await waitFor(() => expect(screen.getByText("Could not add README.md").className).toBe("error"));
  expect(dialog().open).toBe(true);
  expect(onClose).not.toHaveBeenCalled();
  expect(button("Cancel").disabled).toBe(false);
  expect(button("README.md").disabled).toBe(false);
  expect(names()).toEqual(["src/", "README.md"]);
  expect(onAdd).toHaveBeenCalledTimes(1);
});

test("picking again clears the last add's error while it runs", async () => {
  backend({ browse_files: browse() });
  let attempt = 0;
  let finish!: (err: string | null) => void;
  fileDialog(() => (++attempt === 1 ? Promise.resolve("first failed") : new Promise<string | null>((resolve) => (finish = resolve))));
  await open("app/");
  fireEvent.click(button("README.md"));
  await screen.findByText("first failed");
  fireEvent.click(button("README.md"));
  await waitFor(() => expect(screen.queryByText("first failed")).toBeNull());
  expect(button("Cancel").disabled).toBe(true);
  await act(async () => finish(null));
});

test("moving to another folder clears the add's error", async () => {
  backend({ browse_files: browse() });
  fileDialog(async () => "Could not add it");
  await open("app/");
  fireEvent.click(button("README.md"));
  await screen.findByText("Could not add it");
  await open("src/");
  expect(screen.queryByText("Could not add it")).toBeNull();
  expect(screen.queryByRole("paragraph", { name: /error/ })).toBeNull();
  expect(document.querySelector(".error")).toBeNull();
});

test("Cancel closes the dialog", () => {
  const { onClose, onAdd } = fileDialog();
  fireEvent.click(button("Cancel"));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(dialog().open).toBe(false);
  expect(onAdd).not.toHaveBeenCalled();
});

test("closing gives focus back to what had it before the dialog opened", () => {
  const before = document.createElement("button");
  document.body.append(before);
  before.focus();
  const { unmount } = fileDialog();
  expect(document.activeElement).toBe(dialog());
  unmount();
  expect(document.activeElement).toBe(before);
  before.remove();
});

test("closing leaves focus alone when what had it is gone", () => {
  const before = document.createElement("button");
  document.body.append(before);
  before.focus();
  const { unmount } = fileDialog();
  before.remove();
  const focus = vi.spyOn(before, "focus");
  unmount();
  expect(focus).not.toHaveBeenCalled();
});
