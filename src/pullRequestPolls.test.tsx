// The error under a folder's pull request list: it shows after the folder has failed for 90 s in a row, and the
// last list stays meanwhile.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { usePullRequestPolls } from "./project";
import { prCache } from "./util";


const pr = { number: 1, title: "PR 1", headRefName: "b", url: "u", checks: { state: "passed", failing: [] }, readyToMerge: true, involved: true };

let failing = false;
const advance = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

beforeEach(() => {
  vi.useFakeTimers();
  localStorage.clear();
  prCache.clear();
  failing = false;
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd !== "pull_requests") throw new Error(`not mocked: ${cmd}`);
    if (failing) throw new Error("operation timed out");
    return [pr];
  });
});
afterEach(() => {
  vi.useRealTimers();
  prCache.clear();
});

const mount = () => renderHook(() => usePullRequestPolls(["/a"], true, () => {}, { current: () => true }, () => ""));

test("a failed poll keeps the list and shows its error only after 90 s of failures, and a success clears it", async () => {
  const { result } = mount();
  await advance(0);
  expect(prCache.get("/a")).toEqual([pr]);
  failing = true;
  await advance(5000);
  expect(result.current.prsErrors).toEqual({});
  await advance(55000);
  expect(result.current.prsErrors).toEqual({});
  expect(prCache.get("/a")).toEqual([pr]);
  await advance(35000);
  expect(result.current.prsErrors["/a"]).toContain("operation timed out");
  expect(prCache.get("/a")).toEqual([pr]);
  failing = false;
  await advance(5000);
  expect(result.current.prsErrors).toEqual({});
});

test("a folder with no list yet shows its first error at once", async () => {
  failing = true;
  const { result } = mount();
  await advance(0);
  expect(result.current.prsErrors["/a"]).toContain("operation timed out");
});
