import { renderHook } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { useChatScroll } from "./useChatScroll";

afterEach(() => vi.unstubAllGlobals());

// A list 100px high holding 1000px of lines, scrolled to `top`; returns it with what tells it that it changed size.
function listAt(top: number) {
  let resized = () => {};
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resized = callback;
      }
      observe() {}
      disconnect() {}
    },
  );
  const el = document.createElement("ol");
  Object.defineProperties(el, { scrollHeight: { value: 1000 }, clientHeight: { value: 100 } });
  el.scrollTo = vi.fn();
  renderHook(() => useChatScroll({ current: el }, 1, 3));
  vi.mocked(el.scrollTo).mockClear();
  el.scrollTop = top;
  el.dispatchEvent(new Event("scroll"));
  return { el, resized: () => resized() };
}

test("a list at its end stays there when it gets shorter, as the message box grows", () => {
  const { el, resized } = listAt(890);
  resized();
  expect(el.scrollTo).toHaveBeenCalledWith(0, 1000);
});

test("a list the user scrolled up stays where it is when it changes size", () => {
  const { el, resized } = listAt(876);
  resized();
  expect(el.scrollTo).not.toHaveBeenCalled();
});

test("a chat with no list showing, such as a Slack tab's, is left alone", () => {
  const hook = renderHook(() => useChatScroll({ current: null }, 1, 3));
  expect(() => hook.result.current()).not.toThrow();
});
