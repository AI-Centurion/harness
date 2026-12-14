// onDesktop and focusMessageBox (util.tsx): when the app puts the cursor in the agent's message box.
import { afterEach, expect, test, vi } from "vitest";
import { focusMessageBox, onDesktop, phoneLayout } from "./util";

const addBox = () => {
  document.body.innerHTML = '<div class="log-send"><textarea></textarea></div>';
  return document.querySelector("textarea")!;
};
const frames = () => {
  const run: FrameRequestCallback[] = [];
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => run.push(cb));
  return () => run.splice(0).forEach((cb) => cb(0));
};
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  document.body.innerHTML = "";
});

test("the app is on the desktop unless the phone layout matches", () => {
  expect(onDesktop()).toBe(true);
  vi.spyOn(phoneLayout, "matches", "get").mockReturnValue(true);
  expect(onDesktop()).toBe(false);
});

test("on the desktop, the message box takes focus on the next frame, not before", () => {
  const box = addBox();
  const flush = frames();
  focusMessageBox();
  expect(document.activeElement).not.toBe(box);
  flush();
  expect(document.activeElement).toBe(box);
});

test("on a phone nothing is scheduled or focused", () => {
  const box = addBox();
  const flush = frames();
  vi.spyOn(phoneLayout, "matches", "get").mockReturnValue(true);
  focusMessageBox();
  flush();
  expect(document.activeElement).not.toBe(box);
});

test("with no message box on the page the frame does nothing", () => {
  const flush = frames();
  focusMessageBox();
  expect(flush).not.toThrow();
});
