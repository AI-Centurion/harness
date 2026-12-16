import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, type Mock, vi } from "vitest";
import { DiffView } from "../diff";
import { type QueueItem } from "../util";

export type Handler = (args: any) => unknown;

export type Props = Partial<Parameters<typeof DiffView>[0]>;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
export let handlers: Record<string, Handler> = {};

export function backend(over: Record<string, Handler> = {}) {
  handlers = { pull_request_diff: () => prd(), saved_pull_request_diff: () => null, pending_merge: () => null, ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

export const fail = (message: string) => () => {
  throw message;
};

// A promise the test settles by hand, for what shows while a command is still running.
export function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

export const prd = (over: Record<string, unknown> = {}) => ({
  number: 5,
  title: "Add things",
  headRefName: "feat-x",
  headRefOid: "aaa",
  baseRefName: "main",
  url: "https://github.com/acme/widgets/pull/5",
  state: "OPEN",
  isDraft: false,
  mergeable: "MERGEABLE",
  mergeStateStatus: "CLEAN",
  autoMergeRequest: null,
  autoMergeAllowed: false,
  reviewRequested: false,
  mine: true,
  createdAt: "2026-03-04T12:00:00Z",
  author: null,
  reviewers: null,
  checks: { state: "passed", failing: [] },
  body: "",
  files: [],
  commits: null,
  ...over,
});

export const file = (over: Record<string, unknown> = {}) => ({ path: "a.txt", from: "a.txt", status: "", binary: false, add: 1, del: 2, lines: [], left: 0, ...over });

export const worker = (id: number, over: Partial<QueueItem> = {}) =>
  ({ id, text: `item ${id}`, description: null, state: "working", branch: "feat-x", worker_pane: `%${id}`, step: null, agent_working: false, deklonk: null, kind: null, merged_prs: [], ...over }) as unknown as QueueItem;

export let on: { onMerged: Mock<() => void>; onOpenPr: Mock<(number: number) => void>; onSent: Mock<() => void>; onWorker: Mock<(id: number) => void> };

export let chat: { error: string | null; onOpen: Mock<() => void>; onStart: Mock<(text: string, images: string[], model?: string) => Promise<boolean>> };

export function view(props: Props = {}) {
  on = { onMerged: vi.fn(), onOpenPr: vi.fn(), onSent: vi.fn(), onWorker: vi.fn() };
  chat = { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) };
  return render(<DiffView project="p" name="widgets" cwd="/src/widgets" number={5} workers={[]} production={false} multi={false} chat={chat} {...on} {...props} />);
}

export const button = (name: string | RegExp) => screen.getByRole("button", { name });

export const status = () => screen.getAllByRole("status").map((s) => s.textContent);

// jsdom has no ResizeObserver; the test fires the one the pinned bar registers.
export let resizeBar: () => void;

export let barObserver: { observe: Mock<(el: Element) => void>; disconnect: Mock<() => void> };

beforeEach(() => {
  barObserver = { observe: vi.fn(), disconnect: vi.fn() };
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resizeBar = callback;
      }
      observe = barObserver.observe;
      disconnect = barObserver.disconnect;
    },
  );
  localStorage.clear();
  backend();
  // jsdom has no modal dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

afterEach(() => {
  vi.useRealTimers();
});

export const conflict = { number: 8, title: "Other", headRefName: "other", baseRefName: "main" };
