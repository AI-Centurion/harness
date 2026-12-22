// The sweep's store of each folder's pull requests: an answer older than the list it would replace, and a pull request
// Harness merged.
import { act, renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(() => Promise.resolve(null)), shown: vi.fn(() => Promise.resolve()) }));
afterEach(() => vi.clearAllMocks());
import { makePr } from "../mock/fixtures";
import { forgetMergedPr, type Project, type QueueItem, type Repo, type Row } from "../util";
import { dropMerged, storeSweep, type Swept, usePrSweep } from "./usePrSweep";

const pr = makePr;
const repo = (branch: string) => ({ worktrees: [{ path: "/wt", branch }], branches: [] }) as unknown as Repo;

test("a sweep answer replaces an older list and its working trees", () => {
  const swept: Swept = { "/a": { prs: [pr(1)], worktrees: [], at: 10 }, "/b": { prs: [], worktrees: [], at: 10 } };
  expect(storeSweep(swept, "/a", 20, [[pr(2)], repo("x")])).toEqual({
    "/a": { prs: [pr(2)], worktrees: [{ path: "/wt", branch: "x" }], at: 20 },
    "/b": swept["/b"],
  });
});

test("a sweep answer asked for before a newer list keeps that list, and takes the working trees", () => {
  const swept: Swept = { "/a": { prs: [], worktrees: [], at: 30 } };
  expect(storeSweep(swept, "/a", 20, [[pr(1)], repo("x")])).toEqual({ "/a": { prs: [], worktrees: [{ path: "/wt", branch: "x" }], at: 30 } });
});

test("a folder the sweep found nothing in leaves the store", () => {
  expect(storeSweep({ "/a": { prs: [pr(1)], worktrees: [], at: 10 } }, "/a", 20, null)).toEqual({});
  expect(storeSweep({}, "/a", 20, [[pr(1)], repo("x")])).toEqual({ "/a": { prs: [pr(1)], worktrees: [{ path: "/wt", branch: "x" }], at: 20 } });
});

test("a merged pull request leaves its folder's list, which is then newer than any sweep answer asked for before", () => {
  vi.spyOn(Date, "now").mockReturnValue(50);
  try {
    const swept: Swept = { "/a": { prs: [pr(1), pr(2)], worktrees: [], at: 10 } };
    expect(dropMerged(swept, "/a", 1)).toEqual({ "/a": { prs: [pr(2)], worktrees: [], at: 50 } });
    expect(dropMerged(swept, "/b", 1)).toBe(swept);
  } finally {
    vi.restoreAllMocks();
  }
});

test("the sweep drops a pull request Harness merged until it stops listening", () => {
  const setSwept = vi.fn();
  const { unmount } = renderHook(() => usePrSweep({ projects: [], active: [], allQueue: [], selectedId: null, projectRows: () => [], setSwept }));
  forgetMergedPr("/a", 1);
  expect(setSwept).toHaveBeenCalledTimes(1);
  const update = setSwept.mock.calls[0][0] as (s: Swept) => Swept;
  expect(update({ "/a": { prs: [pr(1), pr(2)], worktrees: [], at: 0 } })["/a"].prs).toEqual([pr(2)]);
  unmount();
  forgetMergedPr("/a", 1);
  expect(setSwept).toHaveBeenCalledTimes(1);
});

const project = (id: string) => ({ id }) as Project;
const item = (id: number, project_id: string, state: QueueItem["state"]) => ({ id, project_id, state }) as QueueItem;
const rows = (p: Project) => [{ cwds: [`/${p.id}`] }] as unknown as Row[];
const sweptCalls = () => vi.mocked(transport.invoke).mock.calls.filter(([c]) => c === "swept_pull_requests").map(([, a]) => a);

function mountSweep(first: QueueItem[], selectedId: string | null) {
  vi.mocked(transport.invoke).mockResolvedValue([]);
  const active = [project("open"), project("closed")];
  return renderHook(({ allQueue }) => usePrSweep({ projects: active, active, allQueue, selectedId, projectRows: rows, setSwept: vi.fn() }), { initialProps: { allQueue: first } });
}

// Mounts the sweep, lets its start-up sweep finish, and returns a function that gives it the next queue list.
async function renderSweep(first: QueueItem[], selectedId: string | null = "open") {
  const view = mountSweep(first, selectedId);
  await act(async () => {});
  vi.mocked(transport.invoke).mockClear();
  return async (allQueue: QueueItem[]) => {
    view.rerender({ allQueue });
    await act(async () => {});
  };
}

test("an item of a closed project moving to review sweeps that project's folder at once", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout"] });
  try {
    const next = await renderSweep([item(1, "closed", "checks")]);
    await next([item(1, "closed", "review")]);
    expect(sweptCalls()).toEqual([{ cwd: "/closed" }]);
    await next([item(1, "closed", "review")]);
    expect(sweptCalls()).toHaveLength(1);
  } finally {
    vi.useRealTimers();
  }
});

test("an item already in review on the first list, or one of the open project, sweeps nothing", async () => {
  const next = await renderSweep([item(1, "closed", "review")]);
  await next([item(1, "closed", "review"), item(2, "open", "checks")]);
  await next([item(1, "closed", "review"), item(2, "open", "review")]);
  expect(sweptCalls()).toEqual([]);
});

test("a new item that arrives in review sweeps its project", async () => {
  const next = await renderSweep([]);
  await next([item(3, "closed", "review")]);
  expect(sweptCalls()).toEqual([{ cwd: "/closed" }]);
});

test("with no project open, an item moving to review still sweeps its project", async () => {
  const next = await renderSweep([item(1, "closed", "checks")], null);
  await next([item(1, "closed", "review")]);
  expect(sweptCalls()).toEqual([{ cwd: "/closed" }]);
});

test("a sweep that is stopped while a folder is checked goes on to no other folder and sets no timer", async () => {
  const timer = vi.spyOn(globalThis, "setTimeout");
  const view = mountSweep([], "open");
  view.unmount();
  await act(async () => {});
  expect(sweptCalls()).toHaveLength(1);
  expect(timer).not.toHaveBeenCalledWith(expect.any(Function), 5 * 60_000);
});

test("a folder whose call fails leaves the store, and a sweep stopped during its last folder sets no timer", async () => {
  vi.mocked(transport.invoke).mockRejectedValue(new Error("not a GitHub repository"));
  const setSwept = vi.fn();
  const timer = vi.spyOn(globalThis, "setTimeout");
  const only = [project("only")];
  const view = renderHook(() => usePrSweep({ projects: only, active: only, allQueue: [], selectedId: null, projectRows: rows, setSwept }));
  view.unmount();
  await act(async () => {});
  const update = setSwept.mock.calls[0][0] as (s: Swept) => Swept;
  expect(update({ "/only": { prs: [pr(1)], worktrees: [], at: 0 } })).toEqual({});
  expect(timer).not.toHaveBeenCalledWith(expect.any(Function), 5 * 60_000);
});
