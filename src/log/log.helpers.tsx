import { act, render } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, vi } from "vitest";
import { type Entry, LogView } from "../log";
import { logPage } from "../mock/ipc";

export type Handler = (args: any) => unknown;

// jsdom has no ResizeObserver; the transcript's height keeping does nothing here.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// `transcript_log` answering from the transcript whose entries `entries()` gives, a page at a time.
export const transcriptLog = (entries: () => unknown[]) => (a: { before?: number; after?: number }) => logPage(entries() as Entry[], a.before, a.after);

// Each command answers from `handlers`, and a transcript with no lines by default; a handler that throws rejects. Unlisted commands resolve to undefined.
export let handlers: Record<string, Handler> = {};

export function backend(over: Record<string, Handler> = {}) {
  handlers = { transcript_log: transcriptLog(() => []), ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

export const fail = (message: string) => () => {
  throw message;
};

// A promise the test settles by hand, for what happens to an answer that arrives after the page has gone.
export function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

// Lets the invokes settle and React re-render.
export const settle = () => act(async () => {});

beforeEach(() => {
  localStorage.clear();
  backend();
});

export type Hunk = { oldStart?: number; oldLines?: number; newStart?: number; newLines?: number; lines: string[] };

export const edit = (key: string, diff?: Hunk[]) => ({ key, time: null, kind: "tool", name: "Edit", arg: "notes.md", diff });

// A worker's log, with Trail off so each tool call is written out, showing `entries`.
export async function logOf(entries: unknown[]) {
  localStorage.setItem("trail:log:s1", "false");
  backend({ transcript_log: transcriptLog(() => entries) });
  const page = render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7" }} />);
  await settle();
  return page;
}

// The Assistant's page.
export type State = { pane: string | null; transcript: string | null; working: boolean };

export const box = () => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=\"Message to Meta\"]")!;

// Following new lines in a conversation's transcript. jsdom lays nothing out: the log's heights are given by hand, and
// its scroll position is kept in a plain field.
export const line = (key: string) => ({ key, time: null, kind: "text", text: `line ${key}` });

// Paging through a long transcript. jsdom lays nothing out: each row is 50 px tall and the log shows 100 px of them.
export const lines = (n: number) => Array.from({ length: n }, (_, i) => line(String(i + 1)));
