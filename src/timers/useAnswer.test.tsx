// What the Mac answers to a command, asked once per set of arguments.
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { useAnswer } from "./useAnswer";

type Args = Record<string, unknown> | null;
const seen = ({ answer, error }: { answer: unknown; error: unknown }) => ({ answer, error });
const settle = () => act(async () => {});
const ask = (args: Args, command = "names") => renderHook(({ c, a }: { c: string; a: Args }) => useAnswer<string[]>(c, a), { initialProps: { c: command, a: args } });

beforeEach(() => {
  vi.mocked(invoke).mockReset();
});

test("asks nothing and answers nothing while there are no arguments", async () => {
  const { result } = ask(null);
  await settle();
  expect(vi.mocked(invoke).mock.calls).toEqual([]);
  expect(seen(result.current)).toEqual({ answer: null, error: null });
});

test("answers what the Mac answers, asked once with the arguments", async () => {
  vi.mocked(invoke).mockResolvedValue(["A"]);
  const { result, rerender } = ask({ project: "p" });
  expect(seen(result.current)).toEqual({ answer: null, error: null });
  await settle();
  expect(seen(result.current)).toEqual({ answer: ["A"], error: null });
  rerender({ c: "names", a: { project: "p" } });
  await settle();
  expect(vi.mocked(invoke).mock.calls).toEqual([["names", { project: "p" }]]);
});

test("an error is in error, as text", async () => {
  vi.mocked(invoke).mockRejectedValue(new Error("offline"));
  const { result } = ask({ project: "p" });
  await settle();
  expect(seen(result.current)).toEqual({ answer: null, error: "Error: offline" });
});

test("new arguments drop the old answer until theirs comes, and a late answer to the old ones is dropped", async () => {
  const pending: Record<string, { resolve: (v: unknown) => void; reject: (e: unknown) => void }> = {};
  vi.mocked(invoke).mockImplementation(((_: string, a: { project: string }) => new Promise<unknown>((resolve, reject) => (pending[a.project] = { resolve, reject }))) as typeof invoke);
  const { result, rerender } = ask({ project: "p" });
  rerender({ c: "names", a: { project: "q" } });
  await act(async () => pending.p.resolve(["old"]));
  expect(seen(result.current)).toEqual({ answer: null, error: null });
  await act(async () => pending.q.resolve(["new"]));
  expect(seen(result.current)).toEqual({ answer: ["new"], error: null });
  rerender({ c: "names", a: { project: "r" } });
  expect(seen(result.current)).toEqual({ answer: null, error: null });
  rerender({ c: "names", a: { project: "s" } });
  await act(async () => pending.r.reject("late"));
  expect(seen(result.current)).toEqual({ answer: null, error: null });
});

test("another command is asked again", async () => {
  vi.mocked(invoke).mockResolvedValue([]);
  const { rerender } = ask({ project: "p" });
  await settle();
  rerender({ c: "other", a: { project: "p" } });
  await settle();
  expect(vi.mocked(invoke).mock.calls).toEqual([
    ["names", { project: "p" }],
    ["other", { project: "p" }],
  ]);
});

test("an answer to old arguments that comes after the new ones' answer does not replace it", async () => {
  const pending: Record<string, (v: unknown) => void> = {};
  vi.mocked(invoke).mockImplementation(((_: string, a: { project: string }) => new Promise<unknown>((resolve) => (pending[a.project] = resolve))) as typeof invoke);
  const { result, rerender } = ask({ project: "p" });
  rerender({ c: "names", a: { project: "q" } });
  await act(async () => pending.q(["new"]));
  await act(async () => pending.p(["old"]));
  expect(seen(result.current)).toEqual({ answer: ["new"], error: null });
});
