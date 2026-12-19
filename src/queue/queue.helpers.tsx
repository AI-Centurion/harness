import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, vi } from "vitest";
import { makeItem, makeProject } from "../mock/fixtures";
import { BriefView } from "../queue";

export const item = makeItem;

export const project = (id: string, name: string, archived = false) => makeProject(id, name, { archived });

type Handler = (args: any) => unknown;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
let handlers: Record<string, Handler> = {};

export function backend(over: Record<string, Handler> = {}) {
  handlers = { queue_history: () => [], queue_brief: () => "", ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}

export const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

// A promise the test settles by hand, for what shows while a command is still running.
export function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

export const settle = () => act(async () => {});

export const btn = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

// The item's buttons, leaving out the ticket, which acts as a button only to open it for editing, and the automerge
// flame left of the title.
export const buttons = () => screen.getAllByRole<HTMLButtonElement>("button").filter((b) => b.tagName === "BUTTON" && !b.classList.contains("automerge-toggle"));

export const noBtn = (name: string | RegExp) => expect(screen.queryByRole("button", { name })).toBeNull();

export const h3s = () => screen.queryAllByRole("heading", { level: 3 }).map((h) => h.textContent);

beforeEach(() => {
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

afterEach(() => vi.unstubAllGlobals());

// --- BriefView ---

type BriefProps = Parameters<typeof BriefView>[0];

const briefProps = (over: Partial<BriefProps> = {}): BriefProps => ({
  item: item(),
  error: null,
  personas: null,
  projects: [],
  call: vi.fn(async () => true),
  running: undefined,
  chat: { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) },
  onDelete: vi.fn(),
  onArchive: vi.fn(),
  onMoved: vi.fn(),
  onPr: vi.fn(),
  ...over,
});

export async function brief(over: Partial<BriefProps> = {}) {
  const p = briefProps(over);
  const r = render(<BriefView {...p} />);
  await settle();
  const rerender = async (more: Partial<BriefProps>) => {
    r.rerender(<BriefView {...p} {...more} />);
    await settle();
  };
  return { ...r, p, rerender };
}

export const stateLine = () => document.querySelector(".queue-state")!;

export const menu = (name: string) => screen.queryByRole("combobox", { name }) as HTMLSelectElement | null;

export const options = (name: string) => [...menu(name)!.options].map((o) => [o.value, o.textContent]);

export const text = (dialog: HTMLElement) => dialog.querySelector("p")!.textContent;
