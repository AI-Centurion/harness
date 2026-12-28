import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useSessions } from "./useSessions";

// The hook with every setter a mock, on a back end whose project list fails with "Mac unreachable".
function sessions() {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "list_projects") throw "Mac unreachable";
    return [];
  });
  const setLoadError = vi.fn();
  const setters = { setSessionsFetches: vi.fn(), setSessions: vi.fn(), setSessionsDone: vi.fn(), setTmuxSessions: vi.fn(), setProjects: vi.fn(), setDialog: vi.fn(), setLoadError };
  const { result } = renderHook(() => useSessions({ ...setters, loadStarted: () => 0, loadLanded: () => {} }));
  return { result, setLoadError, setProjects: setters.setProjects };
}

test("a project list that fails to load shows why and keeps the last list", async () => {
  const { setLoadError, setProjects } = sessions();
  await act(async () => {});
  expect(setLoadError).toHaveBeenCalledWith("Mac unreachable");
  expect(setProjects).not.toHaveBeenCalled();
});

test("a quiet reload that fails, as the phone's poll, shows no error", async () => {
  const { result, setLoadError } = sessions();
  await act(async () => {});
  setLoadError.mockClear();
  await act(async () => void (await result.current.load(true)));
  expect(setLoadError).not.toHaveBeenCalled();
});

test("only the latest of two loads that fail shows its error", async () => {
  const { result, setLoadError } = sessions();
  await act(async () => {});
  setLoadError.mockClear();
  await act(async () => void (await Promise.all([result.current.load(), result.current.load()])));
  expect(setLoadError).toHaveBeenCalledTimes(1);
});

test("a load that answers after a newer one is dropped, and the sessions and tmux lists load", async () => {
  const answers: ((p: unknown) => void)[] = [];
  vi.mocked(invoke).mockImplementation((cmd: string) => (cmd === "list_projects" ? new Promise((resolve) => answers.push(resolve)) : Promise.resolve(["s"])) as never);
  const setters = { setSessionsFetches: vi.fn(), setSessions: vi.fn(), setSessionsDone: vi.fn(), setTmuxSessions: vi.fn(), setProjects: vi.fn(), setDialog: vi.fn(), setLoadError: vi.fn() };
  const { result } = renderHook(() => useSessions({ ...setters, loadStarted: () => 0, loadLanded: () => {} }));
  const second = result.current.load();
  await act(async () => {
    answers[1]([{ id: "new", project_contexts: [] }]);
    await second;
    answers[0]([{ id: "old", project_contexts: [] }]);
  });
  expect(setters.setProjects.mock.calls).toEqual([[[{ id: "new", project_contexts: [] }]]]);
  await act(async () => void (await Promise.all([result.current.loadSessions(), result.current.loadTmux()])));
  expect(setters.setSessions).toHaveBeenCalledWith(["s"]);
  expect(setters.setTmuxSessions).toHaveBeenCalledWith(["s"]);
});

test("a reload keeps a dialog open only for a project that is still there and not archived", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "list_projects" ? [{ id: "live", archived: false, project_contexts: [] }, { id: "shelved", archived: true, project_contexts: [] }] : []));
  const setDialog = vi.fn();
  const setters = { setSessionsFetches: vi.fn(), setSessions: vi.fn(), setSessionsDone: vi.fn(), setTmuxSessions: vi.fn(), setProjects: vi.fn(), setDialog, setLoadError: vi.fn() };
  renderHook(() => useSessions({ ...setters, loadStarted: () => 0, loadLanded: () => {} }));
  await act(async () => {});
  const keep = setDialog.mock.calls[0][0] as (d: { id: string } | null) => { id: string } | null;
  const live = { id: "live" };
  expect(keep(live)).toBe(live);
  expect(keep({ id: "shelved" })).toBeNull();
  expect(keep({ id: "gone" })).toBeNull();
  expect(keep(null)).toBeNull();
});
