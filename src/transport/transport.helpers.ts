import { afterEach, beforeEach, expect, vi } from "vitest";

export const T0 = Date.UTC(2026, 0, 1, 12);

// A reply the fake server gives to one request: a status and body, a thrown error, or one the test answers later.
export type Reply = { status: number; body?: string } | { error: unknown } | Held;

export type Held = { held: true; answer: (status: number, body?: string) => void; fail: (e: unknown) => void };

export let queues: Map<string, Reply[]>;

export const fetchMock = vi.fn((url: string, init: RequestInit = {}) => {
  const signal = init.signal;
  const aborted = () => new DOMException("The operation was aborted.", "AbortError");
  if (signal?.aborted) return Promise.reject(aborted());
  const next = queues.get(url)?.shift() ?? { status: 200 };
  return new Promise<Response>((resolve, reject) => {
    signal?.addEventListener("abort", () => reject(aborted()));
    if ("held" in next) {
      next.answer = (status, body) => resolve(new Response(body ?? null, { status }));
      next.fail = reject;
    } else if ("error" in next) reject(next.error);
    else resolve(new Response(next.body ?? null, { status: next.status }));
  });
});

export function reply(url: string, ...replies: Reply[]) {
  queues.set(url, [...(queues.get(url) ?? []), ...replies]);
}

export function hold(url: string): Held {
  const h: Held = { held: true, answer: () => {}, fail: () => {} };
  reply(url, h);
  return h;
}

export const requests = (url: string) => fetchMock.mock.calls.filter(([u]) => u === url);

export class FakeSocket {
  static OPEN = 1;
  static all: FakeSocket[] = [];
  readyState = 0;
  binaryType = "blob";
  sent: string[] = [];
  closed = false;
  onmessage: ((e: { data: unknown }) => void) | null = null;
  onclose: ((e: { code: number; wasClean: boolean }) => void) | null = null;
  constructor(public url: string) {
    FakeSocket.all.push(this);
  }
  send(message: string) {
    this.sent.push(message);
  }
  // As in a browser, the close event comes after close() returns.
  close() {
    this.closed = true;
    this.readyState = 3;
    queueMicrotask(() => this.onclose?.({ code: 1000, wasClean: true }));
  }
  // What the Mac does on the other end.
  open() {
    this.readyState = FakeSocket.OPEN;
    this.onmessage?.({ data: JSON.stringify({ opened: true }) });
  }
  say(message: object | ArrayBuffer) {
    this.onmessage?.({ data: message instanceof ArrayBuffer ? message : JSON.stringify(message) });
  }
  drop(code = 1006, wasClean = false) {
    this.readyState = 3;
    this.onclose?.({ code, wasClean });
  }
}

export const socket = (n = -1) => FakeSocket.all.at(n)!;

export let doc: EventTarget & { hidden: boolean };

export let win: EventTarget & { open: ReturnType<typeof vi.fn> };

export let loc: { hash: string; pathname: string; search: string; protocol: string; host: string; hostname: string; href: string; reload: ReturnType<typeof vi.fn> };

export let history: { replaceState: ReturnType<typeof vi.fn> };

export let tab: { opener: unknown; location: { href: string }; close: ReturnType<typeof vi.fn> } | null;

export let t: typeof import("../transport");

export let log: typeof import("../connlog");

export async function load(opts: { hidden?: boolean; hash?: string; protocol?: string; desktop?: boolean; noRandomUUID?: boolean } = {}) {
  vi.resetModules();
  doc = Object.assign(new EventTarget(), { hidden: opts.hidden ?? false });
  tab = { opener: "the app", location: { href: "" }, close: vi.fn() };
  win = Object.assign(new EventTarget(), { open: vi.fn(() => tab) }, opts.desktop ? { __TAURI_INTERNALS__: {} } : {});
  const protocol = opts.protocol ?? "http:";
  loc = { hash: opts.hash ?? "", pathname: "/app", search: "?x=1", protocol, host: "mac.tail.ts.net:4000", hostname: "mac.tail.ts.net", href: "", reload: vi.fn() };
  history = { replaceState: vi.fn() };
  const store = new Map<string, string>([["phoneWelcomeDone", "1"]]);
  vi.stubGlobal("window", win);
  vi.stubGlobal("document", doc);
  vi.stubGlobal("location", loc);
  vi.stubGlobal("history", history);
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
    removeItem: (k: string) => void store.delete(k),
  });
  vi.stubGlobal("navigator", { onLine: true, userAgent: "test" });
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.stubGlobal("fetch", fetchMock);
  vi.stubGlobal("WebSocket", FakeSocket);
  if (opts.noRandomUUID) vi.stubGlobal("crypto", { getRandomValues: (a: Uint8Array) => a.fill(7) });
  t = await import("../transport");
  log = await import("../connlog");
}

export const settle = () => vi.advanceTimersByTimeAsync(0);

export const wait = (ms: number) => vi.advanceTimersByTimeAsync(ms);

// Moves the clock without running any timer, as a slow answer does.
export const later = (ms: number) => vi.setSystemTime(Date.now() + ms);

export const entries = (kind?: string) => log.connectionLog.entries().filter((e) => !kind || e.kind === kind);

export const texts = (kind: string) => entries(kind).map((e) => e.text);

export const kinds = () => entries().map((e) => e.kind);

export function show(hidden: boolean) {
  doc.hidden = hidden;
  doc.dispatchEvent(new Event("visibilitychange"));
}

// The bar has been red for 10 seconds: a failed check, then one that never answers.
export async function loseMac() {
  reply("/sw.js", { status: 502 });
  const retry = hold("/sw.js");
  await t.checkConnection();
  await wait(10_000);
  expect(t.connection.reachable()).toBe(false);
  return retry;
}

export async function openTerminal(id = "t1", output = { onmessage: vi.fn() }) {
  const opened = t.invoke("open_terminal", { id, session: `session-${id}`, rows: 24, cols: 80, onOutput: output });
  socket().open();
  await opened;
  return socket();
}

beforeEach(() => {
  vi.useFakeTimers({ now: T0 });
  queues = new Map();
  fetchMock.mockClear();
  FakeSocket.all = [];
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
