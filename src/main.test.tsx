// The page main.tsx draws: the app, or the crash page when drawing it throws.
import { act } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

const app = vi.hoisted(() => ({ error: null as Error | null }));
vi.mock("./App", () => ({
  default: function App() {
    if (app.error) throw app.error;
    return <p>The app</p>;
  },
}));
vi.mock("./follow/start", () => ({ startFollow: () => {} }));
vi.mock("./startup/StartupAnimation", () => ({ StartupAnimation: () => null }));
vi.mock("./styles.css", () => ({}));

beforeEach(() => {
  vi.resetModules();
  document.body.innerHTML = '<div id="root"></div>';
  vi.spyOn(console, "error").mockImplementation(() => {});
});

afterEach(() => {
  app.error = null;
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function load() {
  await act(() => import("./main"));
  return document.getElementById("root")!;
}

test("draws the app while it draws without an error", async () => {
  const root = await load();
  expect(root.textContent).toBe("The app");
  expect(root.querySelector("main.offline")).toBeNull();
});

test("an error while drawing shows its message and the components it happened in", async () => {
  app.error = new Error("Cannot read the queue");
  const root = await load();
  const main = root.querySelector("main.offline")!;
  expect([...main.children].map((c) => c.tagName)).toEqual(["DIV", "H1", "P", "PRE", "BUTTON"]);
  expect(main.querySelector("div.window-drag-strip")!.hasAttribute("data-tauri-drag-region")).toBe(true);
  expect(main.querySelector("h1")!.textContent).toBe("Harness stopped showing this window");
  expect(main.querySelector("p")!.textContent).toBe("Something went wrong while drawing the page. Reload to try again; copy the text below if you report it.");
  const pre = main.querySelector("pre")!;
  expect(pre.textContent).toMatch(/^Cannot read the queue\n\s*at App/);
  expect(pre.style.userSelect).toBe("text");
  expect(pre.style.whiteSpace).toBe("pre-wrap");
  expect(pre.style.textAlign).toBe("left");
  expect(root.textContent).not.toContain("The app");
});

test("Reload on the crash page reloads the window", async () => {
  const reload = vi.fn();
  vi.stubGlobal("location", { ...location, reload });
  app.error = new Error("Cannot read the queue");
  const root = await load();
  expect(reload).not.toHaveBeenCalled();
  act(() => root.querySelector<HTMLButtonElement>("main.offline button")!.click());
  expect(reload).toHaveBeenCalledTimes(1);
});
