// The project commands that show their change at once: the change before the back end answers, the rollback and error
// when it fails, the error a form gets, and the one for a project that is still saving.
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { makeProject } from "../mock/fixtures";
import { useProjectCommands } from "./useProjectCommands";

// A promise the test settles by hand, for what shows while a command is still running.
function later() {
  let resolve!: (v: unknown) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

let pending: ReturnType<typeof later>;
beforeEach(() => {
  pending = later();
  vi.mocked(invoke).mockImplementation(() => pending.promise as never);
});

const project = makeProject("p1", "Harness", { production: false, automatic: false, archived: true, pr_visibility: {} });

function setup() {
  const reload = vi.fn();
  const hook = renderHook(() => useProjectCommands({ reload }));
  act(() => hook.result.current.setLoadedProjects([project]));
  return { ...hook, reload };
}

test("a switch shows its change at once, keeps the project busy until the back end answers, then reloads", async () => {
  const { result, reload } = setup();
  act(() => result.current.toggleQuality(project));
  expect(invoke).toHaveBeenCalledWith("set_project_production", { id: "p1", production: true });
  expect(result.current.projects[0].production).toBe(true);
  expect([...result.current.busyProjects]).toEqual([["p1", "set_project_production"]]);
  await act(async () => pending.resolve(undefined));
  expect(result.current.busyProjects.size).toBe(0);
  expect(result.current.projects[0].production).toBe(true);
  expect(reload).toHaveBeenCalledTimes(1);
  expect(result.current.projectError).toBeNull();
});

test("a failed switch puts the project back and shows the error until the next command succeeds", async () => {
  const { result } = setup();
  act(() => result.current.toggleAutomatic(project));
  expect(result.current.projects[0].automatic).toBe(true);
  await act(async () => pending.reject("Offline"));
  expect(result.current.projects[0].automatic).toBe(false);
  expect(result.current.projectError).toBe("Offline");
  pending = later();
  act(() => result.current.toggleAutomatic(project));
  await act(async () => pending.resolve(undefined));
  expect(result.current.projectError).toBeNull();
});

test("a failed unarchive keeps its own error, for that project, and leaves the sidebar's alone", async () => {
  const { result } = setup();
  act(() => void result.current.unarchive("p1"));
  expect(result.current.projects[0].archived).toBe(false);
  await act(async () => pending.reject("No such project"));
  expect(result.current.projects[0].archived).toBe(true);
  expect(result.current.unarchiveError).toEqual({ id: "p1", message: "No such project" });
  expect(result.current.projectError).toBeNull();
  pending = later();
  act(() => void result.current.unarchive("p1"));
  await act(async () => pending.resolve(undefined));
  expect(result.current.unarchiveError).toBeNull();
});

test("a form's command throws the back end's error and puts the project back", async () => {
  const { result } = setup();
  let error!: Promise<unknown>;
  act(() => void (error = result.current.setPrVisibility(project, { "/p1": "all" }).then(() => null, (e) => e)));
  expect(result.current.projects[0].pr_visibility).toEqual({ "/p1": "all" });
  await act(async () => pending.reject("Not allowed"));
  expect(await error).toBe("Not allowed");
  expect(result.current.projects[0].pr_visibility).toEqual({});
  expect(result.current.projectError).toBeNull();
});

test("a form's command while another runs on the project says it is still saving", async () => {
  const { result } = setup();
  act(() => void result.current.setDependabotPrs(project, true, {}));
  let second!: Promise<void>;
  act(() => void (second = result.current.setAccount(project, "work")));
  await expect(second).rejects.toBe("Another change to this project is still saving.");
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(result.current.projects[0].dependabot_prs).toBe(true);
});
