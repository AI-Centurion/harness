// Saving the selection and each project's view, and showing a project's saved view again: nothing is saved while
// following someone or while the view loads, a view opened meanwhile stays, and a late answer is ignored.
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { type View } from "../util";
import { isFollowing } from "../follow/session";
import { SELECTION_KEY } from "./storedSelection";
import { useSavedView } from "./useSavedView";

vi.mock("../follow/session", () => ({ isFollowing: vi.fn(() => false) }));

// The answers to `get_project_state`, settled by the test, per project id.
let answers: Map<string, (state: Record<string, unknown>) => void>;
beforeEach(() => {
  localStorage.clear();
  answers = new Map();
  vi.mocked(isFollowing).mockReturnValue(false);
  vi.mocked(invoke).mockImplementation(((cmd: string, args: { id: string }) =>
    cmd === "get_project_state" ? new Promise((resolve) => answers.set(args.id, resolve)) : Promise.resolve()) as never);
});

const pr: View = { session: "project", pr: 7, cwd: "/p1" };
const transcript: View = { session: "abc" };
const saves = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "save_project_state");
const stored = () => JSON.parse(localStorage.getItem(SELECTION_KEY) ?? "null");

type Saved = { project: string | null; view: View | null; brief: number | null };
function setup(saved: Saved = { project: null, view: null, brief: null }) {
  return renderHook(
    ({ selectedId, briefId }) => {
      const [view, setView] = useState<View | null>(saved.view);
      return { ...useSavedView({ saved, selectedId, view, briefId, setView }), view, setView };
    },
    { initialProps: { selectedId: saved.project, briefId: saved.brief } },
  );
}

test("the selection goes to this window's storage and the view to the project's saved state", () => {
  const { result, rerender } = setup();
  rerender({ selectedId: "p1", briefId: 4 });
  act(() => result.current.setView(pr));
  expect(stored()).toEqual({ project: "p1", view: pr, brief: 4 });
  expect(saves().at(-1)).toEqual(["save_project_state", { id: "p1", state: { view: pr } }]);
});

test("nothing is saved while following someone", () => {
  vi.mocked(isFollowing).mockReturnValue(true);
  const { result, rerender } = setup();
  rerender({ selectedId: "p1", briefId: null });
  act(() => result.current.setView(pr));
  expect(stored()).toBeNull();
  expect(saves()).toEqual([]);
});

test("at start, a project with no saved view or item shows the project's saved view, and saves none while it loads", async () => {
  const { result } = setup({ project: "p1", view: null, brief: null });
  expect(invoke).toHaveBeenCalledWith("get_project_state", { id: "p1" });
  expect(result.current.viewLoading.current).toBe("p1");
  expect(saves()).toEqual([]);
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.view).toEqual(pr);
  expect(result.current.viewLoading.current).toBeNull();
  expect(saves()).toEqual([["save_project_state", { id: "p1", state: { view: pr } }]]);
});

test("at start, a view or item this window saved opens without asking the project", () => {
  setup({ project: "p1", view: transcript, brief: null });
  setup({ project: "p1", view: null, brief: 3 });
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "get_project_state")).toEqual([]);
});

test("a view opened while the saved one loads stays", async () => {
  const { result } = setup({ project: "p1", view: null, brief: null });
  act(() => result.current.setView(transcript));
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.view).toEqual(transcript);
});

test("a late answer for a project no longer selected is ignored", async () => {
  const { result, rerender } = setup({ project: "p1", view: null, brief: null });
  rerender({ selectedId: "p2", briefId: null });
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.view).toBeNull();
  expect(result.current.viewLoading.current).toBeNull();
});

test("an answer for an older restore is ignored once another project's started", async () => {
  const { result, rerender } = setup({ project: "p1", view: null, brief: null });
  rerender({ selectedId: "p2", briefId: null });
  act(() => result.current.restoreView("p2"));
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.viewLoading.current).toBe("p2");
  await act(async () => answers.get("p2")!({ view: transcript }));
  expect(result.current.view).toEqual(transcript);
});

test("clearing viewLoading cancels the restore", async () => {
  const { result } = setup({ project: "p1", view: null, brief: null });
  result.current.viewLoading.current = null;
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.view).toBeNull();
});

test("a view the caller marks as an unread session is not shown; another view is", async () => {
  const { result, rerender } = setup();
  rerender({ selectedId: "p1", briefId: null });
  const unreadSession = (v: View) => v.session === "abc";
  act(() => result.current.restoreView("p1", unreadSession));
  await act(async () => answers.get("p1")!({ view: transcript }));
  expect(result.current.view).toBeNull();
  act(() => result.current.restoreView("p1", unreadSession));
  await act(async () => answers.get("p1")!({ view: pr }));
  expect(result.current.view).toEqual(pr);
});
