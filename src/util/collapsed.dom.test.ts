import { expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

// Loads the module afresh on a saved list of collapsed groups, or a failure to read it, as the app does at start.
async function load(saved: string[] | Error) {
  vi.resetModules();
  const saves: string[][] = [];
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "save_collapsed_groups") saves.push((args as { groups: string[] }).groups);
    if (cmd !== "get_collapsed_groups") return null;
    if (saved instanceof Error) throw saved;
    return saved;
  });
  const collapsed = await import("./collapsed");
  await collapsed.replaceCollapsed((list) => list);
  saves.length = 0;
  return { collapsed, list: () => collapsed.collapsed, saves };
}

test("a saved Contexts group is read as Project context", async () => {
  const { list } = await load(["p1/Contexts", "Contexts", "p1/Branches"]);
  expect(list()).toEqual(["p1/Project context", "Project context", "p1/Branches"]);
});

test("a heading's click shuts its group, a second opens it, and each is saved", async () => {
  const { collapsed, list, saves } = await load(["p1/Branches"]);
  await collapsed.toggleCollapsed("p1/Work");
  expect(list()).toEqual(["p1/Branches", "p1/Work"]);
  await collapsed.toggleCollapsed("p1/Work");
  expect(list()).toEqual(["p1/Branches"]);
  expect(saves).toEqual([["p1/Branches", "p1/Work"], ["p1/Branches"]]);
});

test("after the list fails to load, a heading's click changes and saves nothing", async () => {
  const { collapsed, list, saves } = await load(new Error("disk gone"));
  expect(collapsed.collapsedError).toBe("Could not load which groups are collapsed: Error: disk gone");
  await collapsed.toggleCollapsed("p1/Work");
  expect(list()).toEqual([]);
  expect(saves).toEqual([]);
});

test("after the list fails to load, a new project gets no shut groups and nothing is saved", async () => {
  const { collapsed, list, saves } = await load(new Error("disk gone"));
  await collapsed.seedCollapsed(["p2"]);
  expect(list()).toEqual([]);
  expect(saves).toEqual([]);
});

test("an older list of shared group names is copied to each project, with Folders read as Project context", async () => {
  const { collapsed, list, saves } = await load(["Folders", "Branches"]);
  await collapsed.seedCollapsed(["p1", "p2"]);
  const copied = ["/", "p1/", "p1/Project context", "p1/Branches", "p2/", "p2/Project context", "p2/Branches"];
  expect(list()).toEqual(copied);
  expect(saves).toEqual([copied]);
});
