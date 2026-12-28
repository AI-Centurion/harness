import { describe, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { NEW_PROJECT_MARK } from "./collapsed";
import type { Project } from "./types";

// A project with `contexts` folders, as the back end lists it.
const project = (id: string, contexts: number) => ({ id, project_contexts: Array.from({ length: contexts }, (_, i) => ({ path: `/src/${i}` })) }) as unknown as Project;

// Loads the two modules afresh on a saved list of collapsed groups, as the app does at start.
async function load(saved: string[] | Error) {
  vi.resetModules();
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd !== "get_collapsed_groups") return null;
    if (saved instanceof Error) throw saved;
    return saved;
  });
  const collapsedModule = await import("./collapsed");
  const filling = await import("./groupsOpenAsTheyFill");
  await collapsedModule.replaceCollapsed((list) => list);
  return { list: () => collapsedModule.collapsed, ...collapsedModule, ...filling };
}

describe("groups that open as a new project fills", () => {
  test("a project seen for the first time starts with every group shut but Project context, and the mark", async () => {
    const g = await load(["/"]);
    await g.seedCollapsed(["p1"]);
    expect(g.list()).toContain("p1/Pull requests");
    expect(g.list()).toContain(`p1/${NEW_PROJECT_MARK}`);
    expect(g.list()).not.toContain("p1/Project context");
  });

  test("a shut group opens when its rows arrive after the first context, and the mark goes", async () => {
    const g = await load(["/", "p1/", "p1/Branches", "p1/Pull requests", `p1/${NEW_PROJECT_MARK}`]);
    g.startFilling([project("p1", 1)]);
    await vi.waitFor(() => expect(g.list()).not.toContain(`p1/${NEW_PROJECT_MARK}`));
    g.openFilledGroup("p1", "Branches");
    g.openFilledGroup("p1", "Pull requests");
    await vi.waitFor(() => expect(g.list()).toEqual(["/", "p1/"]));
    // Opened together, so the second one's animation comes after the first's.
    expect(g.openedAsFilled.get("p1/Branches")?.place).toBe(0);
    expect(g.openedAsFilled.get("p1/Pull requests")?.place).toBe(1);
  });

  test("a project still without a context keeps its groups shut", async () => {
    const g = await load(["/", "p1/", "p1/Branches", `p1/${NEW_PROJECT_MARK}`]);
    g.startFilling([project("p1", 0)]);
    g.openFilledGroup("p1", "Branches");
    await g.replaceCollapsed((list) => list);
    expect(g.list()).toContain("p1/Branches");
    expect(g.list()).toContain(`p1/${NEW_PROJECT_MARK}`);
  });

  test("a group the user toggled while the project fills stays as the user left it", async () => {
    const g = await load(["/", "p1/", "p1/Branches", `p1/${NEW_PROJECT_MARK}`]);
    g.startFilling([project("p1", 1)]);
    await g.toggleGroup("p1/Branches");
    await g.toggleGroup("p1/Branches");
    g.openFilledGroup("p1", "Branches");
    await g.replaceCollapsed((list) => list);
    expect(g.list()).toContain("p1/Branches");
  });

  test("an older project, without the mark, never opens its groups by itself", async () => {
    const g = await load(["/", "p1/", "p1/Branches"]);
    g.startFilling([project("p1", 1)]);
    g.openFilledGroup("p1", "Branches");
    await g.replaceCollapsed((list) => list);
    expect(g.list()).toContain("p1/Branches");
  });

  test("while the saved list could not be loaded, nothing replaces it or is saved", async () => {
    const g = await load(new Error("database locked"));
    await g.replaceCollapsed(() => ["p1/Branches"]);
    expect(g.list()).toEqual([]);
    expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "save_collapsed_groups")).toBe(false);
  });

  test("two groups 400 ms apart open on their own, and a group still opens at the very end of the filling", async () => {
    const g = await load(["/", "p1/", "p1/Branches", "p1/Pull requests", "p1/Agents", `p1/${NEW_PROJECT_MARK}`]);
    const start = Date.now();
    const now = vi.spyOn(Date, "now").mockReturnValue(start);
    g.startFilling([project("p1", 1)]);
    g.openFilledGroup("p1", "Branches");
    now.mockReturnValue(start + 400);
    g.openFilledGroup("p1", "Pull requests");
    now.mockReturnValue(start + 120_000);
    g.openFilledGroup("p1", "Agents");
    now.mockRestore();
    expect(g.openedAsFilled.get("p1/Pull requests")?.place).toBe(0);
    expect(g.openedAsFilled.get("p1/Agents")?.place).toBe(0);
  });
});
