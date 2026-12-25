import { fireEvent, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { backend, calls, folder, panel, heading, settle } from "./SessionPanel.helpers";

test("Project context names each folder by its origin, and removes one", async () => {
  backend({ folder_repos: ({ paths }) => paths.map((p: string) => (p === "/ctx/one" ? "org/one" : null)) });
  const r = panel({ project: { project_contexts: [{ path: "/ctx/one", tmux_session: null }, { path: "/ctx/two", tmux_session: null }] } });
  expect(await screen.findByText("org/one")).toBeTruthy();
  expect(calls("folder_repos")).toEqual([{ paths: ["/ctx/one", "/ctx/two"] }]);
  expect(screen.getByText("two").closest("li")!.title).toBe("/ctx/two");
  const remove = screen.getByRole("button", { name: "Remove org/one from this project's context (the folder stays on disk)" });
  expect(remove.title).toBe("Remove org/one from this project's context (the folder stays on disk)");
  fireEvent.click(remove);
  expect(r.onRemoveProjectContext).toHaveBeenCalledWith("/ctx/one");
  expect(r.onAddContexts).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Show the files in two" }));
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
});

test("Project context keeps folder names when origins cannot be read, and asks nothing with no folders", async () => {
  backend({
    folder_repos: () => {
      throw "no git";
    },
  });
  const first = panel({ project: { project_contexts: [{ path: "/ctx/one", tmux_session: null }] } });
  await settle();
  expect(screen.getByText("one")).toBeTruthy();
  first.unmount();
  vi.mocked(invoke).mockClear();
  panel();
  await settle();
  expect(calls("folder_repos")).toEqual([]);
  expect(heading("Project context")).toBeTruthy();
});

test("Project context's + opens the Add project context dialog, with no tab named", () => {
  const r = panel();
  const add = screen.getByRole("button", { name: "Add project context" });
  expect(add.title).toBe("Add project context");
  expect(add.className).toBe("add");
  expect(add.closest("h3")!.textContent).toContain("Project context");
  fireEvent.click(add);
  expect(r.onAddContexts).toHaveBeenCalledTimes(1);
  expect(r.onAddContexts).toHaveBeenCalledWith();
});

test("Important files lists the folders' files, then added ones, each opening in the main area", async () => {
  const cwd = folder("r");
  backend({
    markdown_files: () => [
      { label: "README.md", path: `${cwd}/README.md` },
      { label: "CLAUDE.md (global)", path: "/home/.claude/CLAUDE.md" },
    ],
  });
  const r = panel({ cwds: [cwd], project: { files: [`${cwd}/README.md`, `${cwd}/docs/x.md`, "/elsewhere/y.md"] } });
  // README.md shows at once as an added file; the global CLAUDE.md only once the folder's files arrive.
  await screen.findByText("CLAUDE.md (global)");
  const labels = [...document.querySelectorAll(".item.file .label")].map((e) => e.textContent);
  expect(labels).toEqual(["README.md", "CLAUDE.md (global)", "x.md", "y.md"]);
  expect(document.querySelector(".file-context")).toBeNull();
  const button = (label: string) => screen.getByText(label, { selector: ".item.file .label" }).closest("button")!;
  expect(button("README.md").className).toBe("item file");
  expect(button("README.md").parentElement!.title).toBe(`${cwd}/README.md`);
  expect(button("x.md").parentElement!.className).toBe("artifact-row");
  fireEvent.click(button("README.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: `${cwd}/README.md`, label: "README.md", cwd });
  fireEvent.click(button("x.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: `${cwd}/docs/x.md`, label: "x.md", cwd });
  fireEvent.click(button("y.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: "/elsewhere/y.md", label: "y.md", cwd });
  const remove = screen.getByRole("button", { name: "Remove y.md from important files (the file stays on disk)" });
  expect(remove.title).toBe("Remove y.md from important files (the file stays on disk)");
  fireEvent.click(remove);
  expect(r.onRemoveFile).toHaveBeenCalledWith("/elsewhere/y.md");
  fireEvent.click(screen.getByRole("button", { name: "Add an important file" }));
  expect(r.onAddFile).toHaveBeenCalled();
  r.rerender({ session: "p", file: `${cwd}/README.md` });
  expect(button("README.md").getAttribute("aria-current")).toBe("true");
  expect(button("x.md").getAttribute("aria-current")).toBeNull();
  r.rerender({ session: "p", file: "/elsewhere/y.md" });
  expect(button("y.md").getAttribute("aria-current")).toBe("true");
  expect(button("README.md").getAttribute("aria-current")).toBeNull();
});

test("with several folders, important files sit under their folder's name and the global ones come last", async () => {
  const [a, b, c] = [folder("alpha"), folder("beta"), folder("gamma")];
  backend({
    markdown_files: ({ cwd }) => {
      if (cwd === c) throw "unreadable";
      return [
        { label: "README.md", path: `${cwd}/README.md` },
        { label: "CLAUDE.md (global)", path: "/home/.claude/CLAUDE.md" },
      ];
    },
  });
  panel({ cwds: [a, b, c], project: { files: [`${b}/notes.md`, "/elsewhere/y.md"] } });
  await screen.findAllByText("README.md");
  await settle();
  const list = [...document.querySelectorAll(".file-context, .item.file")].map((e) =>
    e.classList.contains("file-context") ? `[${e.textContent}]` : `${e.className}: ${e.textContent}`,
  );
  expect(list).toEqual([
    "[alpha]",
    "item file: README.md",
    "[beta]",
    "item file: README.md",
    "item file: notes.md",
    "item file: CLAUDE.md (global)",
    "item file: y.md",
  ]);
});

test("only the System project's row lists its helper runs", async () => {
  const { SYSTEM_RUNS } = await import("../mock/system");
  backend({ list_system_runs: () => SYSTEM_RUNS });
  const system = panel({ project: { hidden: true } });
  expect(await screen.findByText("#42 in harness")).toBeTruthy();
  expect(heading("Runs")).toBeTruthy();
  system.unmount();
  vi.mocked(invoke).mockClear();
  panel();
  await settle();
  expect(calls("list_system_runs")).toEqual([]);
  expect(screen.queryByText("Runs")).toBeNull();
});

test("a project row with project contexts shows them by name in their group, never their paths as text", async () => {
  backend({ folder_repos: () => [null, null] });
  const { container } = panel({ project: { project_contexts: [{ path: "/ctx/one", tmux_session: null }, { path: "/ctx/two", tmux_session: null }] } });
  await settle();
  expect(screen.getByText("one")).toBeTruthy();
  expect(container.textContent).not.toContain("/ctx/");
});
