import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { APPROVAL_MS, mainTokenAnswers, SIGN_IN_LINK_MS } from "./mainToken";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

// Starts an attempt and returns what its page is told.
function start(back: ReturnType<typeof mainTokenAnswers>, run: string) {
  const onmessage = vi.fn();
  back.create_main_claude_token({ run, onProgress: { onmessage } });
  return onmessage;
}

test("the first attempt to finish fails after the wait and the next saves the token", () => {
  const back = mainTokenAnswers();
  const first = start(back, "a");
  expect(first).toHaveBeenLastCalledWith({ state: "waiting", signInLink: null, codeAsked: false });
  vi.advanceTimersByTime(SIGN_IN_LINK_MS);
  expect(first).toHaveBeenLastCalledWith(expect.objectContaining({ codeAsked: true, signInLink: expect.stringContaining("https://") }));
  vi.advanceTimersByTime(APPROVAL_MS);
  expect(first).toHaveBeenLastCalledWith(expect.objectContaining({ state: "failed" }));
  expect(back.main_claude_token_saved({})).toBe(false);
  const second = start(back, "b");
  vi.advanceTimersByTime(APPROVAL_MS);
  expect(second).toHaveBeenLastCalledWith({ state: "saved" });
  expect(back.main_claude_token_saved({})).toBe(true);
});

test("a pasted token is saved, and a code or cancel for an attempt no longer running does nothing", () => {
  const back = mainTokenAnswers();
  back.send_main_claude_token_code({ run: "gone", code: "abc" });
  expect(() => back.cancel_main_claude_token({ run: "gone" })).not.toThrow();
  expect(back.main_claude_token_saved({})).toBe(false);
  back.save_main_claude_token({ token: "sk-ant-oat01-x" });
  expect(back.main_claude_token_saved({})).toBe(true);
});

test("a code saves the token at once, and a cancelled attempt says nothing more and is not the one that fails", () => {
  const back = mainTokenAnswers();
  const cancelled = start(back, "a");
  back.cancel_main_claude_token({ run: "a" });
  vi.advanceTimersByTime(APPROVAL_MS);
  expect(cancelled).toHaveBeenCalledTimes(1);
  const failed = start(back, "c");
  vi.advanceTimersByTime(APPROVAL_MS);
  expect(failed).toHaveBeenLastCalledWith(expect.objectContaining({ state: "failed" }));
  const coded = start(back, "b");
  back.send_main_claude_token_code({ run: "b", code: "abc" });
  expect(coded).toHaveBeenLastCalledWith({ state: "saved" });
  expect(back.main_claude_token_saved({})).toBe(true);
});
