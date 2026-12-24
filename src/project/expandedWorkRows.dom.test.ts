import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { backend, calls } from "./SessionPanel.helpers";

// The rows are module state, loaded once, so each test imports the module afresh.
let module: typeof import("./expandedWorkRows");

beforeEach(async () => {
  vi.resetModules();
  module = await import("./expandedWorkRows");
});

const fail = (message: string) => () => {
  throw message;
};

test("the expanded rows come from the database, and each click saves its row", async () => {
  backend({ get_expanded_work_rows: () => ["p/a"] });
  const { result } = renderHook(() => module.useExpandedWorkRows());
  await waitFor(() => expect(result.current.rows).toEqual(["p/a"]));
  const saved = calls("save_expanded_work_row").length;
  await act(() => module.toggleExpandedWorkRow("p/b"));
  expect(result.current.rows).toEqual(["p/a", "p/b"]);
  await act(() => module.toggleExpandedWorkRow("p/a"));
  expect(result.current.rows).toEqual(["p/b"]);
  expect(calls("save_expanded_work_row").slice(saved)).toEqual([
    { row: "p/b", expanded: true },
    { row: "p/a", expanded: false },
  ]);
});

test("a row that could not be saved stays expanded and says so, until a later save works", async () => {
  backend({ get_expanded_work_rows: () => [], save_expanded_work_row: fail("disk full") });
  const { result } = renderHook(() => module.useExpandedWorkRows());
  await act(() => module.toggleExpandedWorkRow("p/a"));
  await waitFor(() => expect(result.current).toEqual({ rows: ["p/a"], error: "Could not save which rows are expanded: disk full" }));
  backend({});
  await act(() => module.toggleExpandedWorkRow("p/b"));
  await waitFor(() => expect(result.current).toEqual({ rows: ["p/a", "p/b"], error: null }));
});

test("rows that could not be loaded say so, and the next click loads them again", async () => {
  backend({ get_expanded_work_rows: fail("locked") });
  const { result } = renderHook(() => module.useExpandedWorkRows());
  await waitFor(() => expect(result.current.error).toBe("Could not load which rows are expanded: locked"));
  backend({ get_expanded_work_rows: () => ["p/a"] });
  await act(() => module.toggleExpandedWorkRow("p/b"));
  await waitFor(() => expect(result.current).toEqual({ rows: ["p/a", "p/b"], error: null }));
});
