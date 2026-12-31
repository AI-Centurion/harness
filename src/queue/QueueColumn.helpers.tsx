import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, vi } from "vitest";
import { makeItem } from "../mock/fixtures";
import { QueueColumn } from "../queue";
import type { ArchivedItem, QueueItem } from "../util";

let nextId = 1;

export const item = (over: Partial<QueueItem> = {}) => makeItem({ id: nextId++, ...over });

export const chat = { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) };

export type Props = Parameters<typeof QueueColumn>[0];

export const props = (over: Partial<Props> = {}): Props => ({
  project: "proj",
  name: "Harness",
  items: [],
  error: null,
  personas: null,
  phone: false,
  width: null,
  open: null,
  openLink: null,
  ahead: null,
  paused: false,
  limit: null,
  full: null,
  call: vi.fn(async () => true),
  busy: { items: new Map(), project: false },
  added: 0,
  onOpen: vi.fn(),
  onDelete: vi.fn(),
  onArchive: vi.fn(),
  onArchiveNow: vi.fn(),
  onPr: vi.fn(),
  onIssue: vi.fn(),
  unread: new Set(),
  target: null,
  onTargetShown: vi.fn(),
  openArchived: null,
  onOpenArchived: vi.fn(),
  onNewItem: vi.fn(),
  showShortcut: true,
  ...over,
});

export const show = (over: Partial<Props> = {}) => {
  const p = props(over);
  const r = render(<QueueColumn {...p} />);
  return { ...r, p, aside: r.container.querySelector("aside")!, tickets: r.container.querySelector<HTMLElement>(".queue-tickets")!, rerender: (more: Partial<Props>) => r.rerender(<QueueColumn {...p} {...more} />) };
};

export const settle = () => act(async () => {});

export const li = (id: number) => document.querySelector<HTMLLIElement>(`li[data-id="${id}"]`)!;

export const section = (to: string) => document.querySelector<HTMLElement>(`section[data-to="${to}"]`)!;

export const heading = (label: string) => screen.getByRole("heading", { name: label });

export const btn = (name: string | RegExp, el: HTMLElement = document.body) => within(el).getByRole<HTMLButtonElement>("button", { name });

export let frames: FrameRequestCallback[];

beforeEach(() => {
  localStorage.clear();
  frames = [];
  vi.stubGlobal("requestAnimationFrame", vi.fn((cb: FrameRequestCallback) => frames.push(cb)));
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
  vi.mocked(invoke).mockImplementation(quiet);
});

// Every command resolves to undefined, but the judge's verdicts and the archive to none.
export const quiet = async (cmd: string) => (cmd === "pr_verdicts" || cmd === "list_archived_queue" ? [] : undefined);

afterEach(() => vi.unstubAllGlobals());

export const archived = (over: Partial<ArchivedItem> = {}): ArchivedItem => ({
  ...item({ archived_at: "2026-01-02T00:00:00Z", worker_report: "The report" }),
  times: {} as ArchivedItem["times"],
  spawned: {},
  usage: { models: [], input: 0, output: 0, cache_read: 0, cache_write: 0, agent_secs: 0, sessions: 1 },
  times_line: "Took 5 min",
  usage_line: "1 session",
  ...over,
});

// --- dragging ---

// jsdom lays nothing out: the element under the pointer is whatever the test says.
export const under = (el: Element | null) => (document.elementFromPoint = vi.fn(() => el));

export const capture = vi.fn();

export const down = (el: Element, over: Partial<PointerEventInit> = {}) => fireEvent.pointerDown(el, { button: 0, pointerType: "mouse", clientX: 10, clientY: 10, pointerId: 1, ...over });

export const moveTo = (tickets: Element, x: number, y: number, buttons = 1) => fireEvent.pointerMove(tickets, { clientX: x, clientY: y, buttons, pointerId: 1 });

export const up = (tickets: Element) => fireEvent.pointerUp(tickets, { pointerId: 1 });

beforeEach(() => {
  HTMLElement.prototype.setPointerCapture = capture;
});

export const dragSetup = (over: Partial<Props> = {}) => {
  const items = [item({ id: 51, description: "A" }), item({ id: 52, description: "B" }), item({ id: 53, description: "C", overnight: true }), item({ id: 54, state: "working" }), item({ id: 55, state: "failed" })];
  return { items, ...show({ items, ...over }) };
};

// The pane scrolls while the pointer is within 40 px of its top or bottom edge, faster the nearer.
export const box = (tickets: HTMLElement, height: number) => {
  let top = 0;
  Object.defineProperty(tickets, "scrollTop", { get: () => top, set: (v) => { top = Math.max(0, Math.min(v, height)); }, configurable: true });
  tickets.getBoundingClientRect = () => ({ top: 100, bottom: 300, left: 0, right: 200, width: 200, height: 200, x: 0, y: 100, toJSON() {} });
  return () => top;
};

// The badges beside the sad panda on the Todo heading, each as its mark and hover text.
export const pandas = () =>
  Array.from(section("next").querySelectorAll("h3 svg.panda-badge"), (s) => {
    expect(s.getAttribute("aria-label")).toBe(s.querySelector("title")!.textContent);
    return [s.getAttribute("data-mark"), s.getAttribute("aria-label")];
  });
