import { fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { StartupAnimation } from "./StartupAnimation";

let reducedMotion = false;
let navigation = "navigate";

beforeEach(() => {
  reducedMotion = false;
  navigation = "navigate";
  window.__HARNESS_STARTED_BY_USER__ = true;
  vi.stubGlobal("matchMedia", () => ({ matches: reducedMotion }));
  vi.stubGlobal("performance", { getEntriesByType: () => [{ type: navigation }] });
});
afterEach(() => {
  delete window.__HARNESS_STARTED_BY_USER__;
  vi.unstubAllGlobals();
});

// jsdom has only the prefixed event, which React then listens for.
const endAnimation = (el: Element) => fireEvent(el, new Event("webkitAnimationEnd", { bubbles: true }));
const splash = (container: HTMLElement) => container.querySelector(".startup");

test("a start by the user plays the animation until the app shows", () => {
  const { container } = render(<StartupAnimation />);
  endAnimation(container.querySelector(".startup-wheel")!);
  expect(splash(container)).not.toBeNull();
  endAnimation(splash(container)!);
  expect(splash(container)).toBeNull();
});

test("a restart after an update does not play it, nor does a phone or an invited reader's browser", () => {
  delete window.__HARNESS_STARTED_BY_USER__;
  expect(splash(render(<StartupAnimation />).container)).toBeNull();
});

test("a reload of the page does not play it", () => {
  navigation = "reload";
  expect(splash(render(<StartupAnimation />).container)).toBeNull();
});

test("a Mac set to reduce motion does not play it", () => {
  reducedMotion = true;
  expect(splash(render(<StartupAnimation />).container)).toBeNull();
});
