import { act, renderHook } from "@testing-library/react";
import { expect, test } from "vitest";
import type { Project, View } from "../../util";
import { useNewProjectPage } from "./useNewProjectPage";

const alpha = { id: "p1" } as Project;
const beta = { id: "p2" } as Project;

test("the page shows while the project is empty, and for no project never", () => {
  expect(renderHook(() => useNewProjectPage(alpha, true, null)).result.current.shown).toBe(true);
  expect(renderHook(() => useNewProjectPage(alpha, false, null)).result.current.shown).toBe(false);
  expect(renderHook(() => useNewProjectPage(null, true, null)).result.current.shown).toBe(false);
});

test("once something was added from it, the page stays until the pane shows something else or another project", () => {
  let props: [Project | null, boolean, View | null] = [alpha, true, { session: "s1" } as View];
  const { result, rerender } = renderHook(() => useNewProjectPage(...props));
  act(() => void result.current.keep());
  props = [alpha, false, { session: "s1" } as View];
  rerender();
  expect(result.current.shown).toBe(true);
  props = [alpha, false, { session: "s1", talk: 3 } as unknown as View];
  rerender();
  expect(result.current.shown).toBe(false);
  props = [alpha, false, { session: "s2" } as View];
  rerender();
  expect(result.current.shown).toBe(false);
  props = [beta, false, { session: "s1" } as View];
  rerender();
  expect(result.current.shown).toBe(false);
});

test("keep without a project keeps nothing", () => {
  let props: [Project | null, boolean, View | null] = [null, false, null];
  const { result, rerender } = renderHook(() => useNewProjectPage(...props));
  act(() => void result.current.keep());
  props = [alpha, false, null];
  rerender();
  expect(result.current.shown).toBe(false);
});
