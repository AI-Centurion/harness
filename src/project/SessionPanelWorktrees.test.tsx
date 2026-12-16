import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, folder, worker, panel, heading } from "./SessionPanel.helpers";

test("Working trees lists linked trees and held slots, each opening its file tree", async () => {
  const cwd = folder("r");
  const slot = folder("wt-1");
  const free = folder("wt-2");
  const other = folder("feature");
  backend({
    git_repo: () => ({
      worktrees: [
        { path: slot, branch: null },
        { path: free, branch: "x" },
        { path: other, branch: "f" },
        { path: folder("wtc-1"), branch: "y" },
        { path: folder("wt-3-catty-shad"), branch: null },
        { path: folder("agent-4-dopey-lion"), branch: null },
        { path: folder("wtc-5-mardy-mink"), branch: "chat-branch" },
        { path: "/Users/u/harness-harness/triage/Users-u-r", branch: null },
      ],
      branches: [],
    }),
    browse_files: ({ dir }) => [{ name: "a.md", path: `${dir}/a.md`, dir: false }],
  });
  const workers = [worker(1, { worktree: slot, branch: "item-branch" }), worker(2, { worktree: folder("wtc-5-mardy-mink"), state: "talking" })];
  const r = panel({ cwds: [cwd], workers });
  const slotRow = (await screen.findByText("wt-1 item-branch")).closest("li")!;
  expect(slotRow.className).toBe("item tree");
  expect(slotRow.title).toBe(slot);
  expect(slotRow.style.viewTransitionName).toBe(`tree-${slot.replace(/[^\w-]/g, "_")}`);
  expect(screen.queryByText(/wt-2/)).toBeNull();
  expect(document.querySelector(".nested-trees")).toBeNull();
  expect(screen.queryByText(/wtc-1|wt-3|agent-4|triage/)).toBeNull();
  expect(screen.getByText("wtc-5-mardy-mink chat-branch")).toBeTruthy();
  const show = screen.getByRole("button", { name: "Show the files in feature" });
  expect(show.getAttribute("aria-expanded")).toBe("false");
  expect(show.title).toBe("Show the files in feature");
  fireEvent.click(show);
  const file = await screen.findByText("a.md");
  expect(screen.getByRole("button", { name: "Hide the files in feature" }).getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(file);
  expect(r.onView).toHaveBeenCalledWith({ session: "p", file: `${other}/a.md`, label: "a.md", tree: true });
  r.rerender({ session: "p", file: `${other}/a.md`, tree: true });
  expect(screen.getByText("a.md").closest("button")!.getAttribute("aria-current")).toBe("true");
  r.rerender({ session: "p", file: `${other}/a.md` });
  expect(screen.getByText("a.md").closest("button")!.getAttribute("aria-current")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Hide the files in feature" }));
  expect(screen.queryByText("a.md")).toBeNull();
});

test("a working tree's file tree opens folders in place, and says when a folder is empty or unreadable", async () => {
  const tree = folder("feature");
  backend({
    git_repo: () => ({ worktrees: [{ path: tree, branch: "f" }], branches: [] }),
    browse_files: ({ dir }) => {
      if (dir === tree) return [{ name: "docs", path: `${dir}/docs`, dir: true }, { name: "locked", path: `${dir}/locked`, dir: true }];
      if (dir.endsWith("locked")) throw "Permission denied";
      return [];
    },
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files in feature" }));
  const docs = (await screen.findByText("docs")).closest("button")!;
  expect(docs.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(docs);
  expect(docs.getAttribute("aria-expanded")).toBe("true");
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
  fireEvent.click(screen.getByText("locked"));
  expect(await screen.findByText("Permission denied")).toBeTruthy();
  fireEvent.click(docs);
  expect(screen.queryByText("Nothing to show in this folder.")).toBeNull();
});

test("with several folders, working trees sit under their folder's name", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({ git_repo: ({ cwd }) => ({ worktrees: cwd === a ? [{ path: `${a}-feature`, branch: "f" }] : [], branches: [] }) });
  panel({ cwds: [a, b] });
  const row = (await screen.findByText("alpha-feature")).closest("li")!;
  expect(row.className).toBe("item tree nested");
  expect(row.previousElementSibling!.className).toBe("file-context");
  expect(row.previousElementSibling!.textContent).toBe("alpha");
  expect(document.querySelector(".nested-trees")).toBeTruthy();
  expect(screen.queryByText("beta", { selector: ".file-context" })).toBeNull();
});

test("collapsed Working trees shows each held tree under its agent", async () => {
  const cwd = folder("r");
  const slot = folder("wt-1");
  backend({
    git_repo: () => ({ worktrees: [{ path: slot, branch: "x" }], branches: [] }),
    browse_files: () => [],
  });
  panel({ cwds: [cwd], workers: [worker(1, { worktree: slot, branch: "x" }), worker(2, { worktree: folder("gone") }), worker(3)] });
  await screen.findByText("wt-1 x");
  fireEvent.click(heading("Working trees"));
  const row = (await screen.findByText("wt-1")).closest("li")!;
  expect(row.className).toBe("item tree nested-tree");
  expect(row.title).toBe(slot);
  expect(row.style.viewTransitionName).toBe(`tree-${slot.replace(/[^\w-]/g, "_")}`);
  expect(row.previousElementSibling!.className).toBe("agent-row");
  expect(document.querySelectorAll(".nested-tree")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Show the files in wt-1" }));
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
});
