// A command's answer read again as its arguments change: whether it is fresh, and a late answer for old arguments.
import { renderHook, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend } from "./chat.helpers";
import { usePolled } from "./useChats";

test("after its arguments change, the answer is not fresh until it is read for them", async () => {
  let answer = (id: number) => Promise.resolve(`thread ${id}`);
  backend({ thread: (a: { id: number }) => answer(a.id) });
  const { result, rerender } = renderHook(({ id }) => usePolled<string>("thread", { id }, 0), { initialProps: { id: 1 } });
  await waitFor(() => expect(result.current.fresh).toBe(true));
  answer = () => new Promise(() => {});
  rerender({ id: 2 });
  expect(result.current).toMatchObject({ value: "thread 1", fresh: false });
});

test("an answer for arguments that changed meanwhile is dropped", async () => {
  let late: (answer: string) => void = () => {};
  backend({ thread: (a: { id: number }) => (a.id === 1 ? new Promise<string>((done) => (late = done)) : "thread 2") });
  const { result, rerender } = renderHook(({ id }) => usePolled<string>("thread", { id }, 0), { initialProps: { id: 1 } });
  rerender({ id: 2 });
  await waitFor(() => expect(result.current.value).toBe("thread 2"));
  late("thread 1");
  await new Promise((done) => setTimeout(done, 10));
  expect(result.current).toMatchObject({ value: "thread 2", fresh: true });
});
