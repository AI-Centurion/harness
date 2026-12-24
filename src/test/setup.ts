// Runs before every test file: the app imports as in the desktop app, with Tauri's back end replaced by mocks.
import { vi } from "vitest";

// src/transport.ts picks Tauri's invoke over the phone's HTTP transport when this is present.
(window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};

// Each test sets what a command returns with vi.mocked(invoke); by default `transcript_log` answers a transcript with
// no lines, and every other command resolves to undefined.
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async (cmd: string) => (cmd === "transcript_log" ? { entries: [], start: 0, end: 0 } : undefined)), Channel: class { onmessage = () => {}; } }));

// jsdom has no matchMedia; App.tsx asks it at import whether the screen is touch.
window.matchMedia ??= ((query: string) => ({ matches: false, media: query, onchange: null, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false })) as typeof window.matchMedia;

// jsdom has no ResizeObserver, which the transcript (LogView.tsx), code blocks and the terminal use; here it observes nothing.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// jsdom has no scrollIntoView, which brings the open ticket into view in the queue; here it does nothing.
Element.prototype.scrollIntoView ??= () => {};

// Testing Library unmounts after each test only when vitest's globals are on; they are off here.
import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";
afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});
