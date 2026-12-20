import { afterEach, beforeEach, expect, vi } from "vitest";

export const T0 = Date.UTC(2026, 0, 1, 12);

// A reply the fake Mac gives to one request: a status and body, a thrown error, or one the test answers later.
type Reply = { status: number; body?: string } | { error: unknown } | Held;

// Answered before the request reached the link (a ping waits for the link first), it answers once the request comes.
type Held = { held: true; answer: (status: number, body?: string) => void; fail: (e: unknown) => void; early?: () => void };

let queues: Map<string, Reply[]>;

type Header = Record<string, unknown>;
// The key replies are queued under: `/call/<command>`, `attach` or `ping`.
const keyOf = (h: Header) => (h.op === "call" ? `/call/${h.cmd}` : String(h.op));
const message = (status: number, body?: string) => ({ header: { status }, body: new TextEncoder().encode(body ?? "") });

export const requestMock = vi.fn((header: Header, _body?: Uint8Array) => {
  const next = queues.get(keyOf(header))?.shift() ?? { status: 200 };
  return new Promise<{ header: Header; body: Uint8Array }>((resolve, reject) => {
    if ("held" in next) {
      next.answer = (status, body) => resolve(message(status, body));
      next.fail = reject;
      next.early?.();
    } else if ("error" in next) reject(next.error);
    else resolve(message(next.status, next.body));
  });
});

export function reply(key: string, ...replies: Reply[]) {
  queues.set(key, [...(queues.get(key) ?? []), ...replies]);
}

export function hold(key: string): Held {
  const h: Held = {
    held: true,
    answer: (status, body) => (h.early = () => h.answer(status, body)),
    fail: (e) => (h.early = () => h.fail(e)),
  };
  reply(key, h);
  return h;
}

// Each request sent for `key`, as [header, body].
export const requests = (key: string) => requestMock.mock.calls.filter(([h]) => keyOf(h) === key);

// A terminal's stream in the tunnel, as the page opened it.
export class FakeStream {
  static all: FakeStream[] = [];
  sent: string[] = [];
  closed = false;
  constructor(
    public header: Header,
    private onMessage: (header: Header, body: Uint8Array) => void,
    private onEnd: () => void,
  ) {
    FakeStream.all.push(this);
  }
  send(header: object) {
    this.sent.push(JSON.stringify(header));
  }
  // Ended by the page.
  end() {
    this.closed = true;
  }
  // What the Mac does on the other end.
  open() {
    this.onMessage({ opened: true }, new Uint8Array());
  }
  say(m: object | ArrayBuffer) {
    if (m instanceof ArrayBuffer) this.onMessage({}, new Uint8Array(m));
    else this.onMessage(m as Header, new Uint8Array());
  }
  drop() {
    this.onEnd();
  }
}

export const stream = (n = -1) => FakeStream.all.at(n)!;

// The tunnel the loader opened; `connect` opens another once it closed.
export class FakeLink {
  closed = false;
  request = requestMock;
  stream(header: Header, _body: unknown, onMessage: (h: Header, b: Uint8Array) => void, onEnd: () => void) {
    return new FakeStream(header, onMessage, onEnd);
  }
}
export let harness: { link: FakeLink; access: string; room: string; connect: ReturnType<typeof vi.fn> };

export let doc: EventTarget & { hidden: boolean };

export let win: EventTarget & { open: ReturnType<typeof vi.fn> };

export let loc: { protocol: string; hash: string; pathname: string; search: string; href: string; reload: ReturnType<typeof vi.fn> };


export let tab: { opener: unknown; location: { href: string }; close: ReturnType<typeof vi.fn> } | null;

export let t: typeof import("../transport");

export let log: typeof import("../connlog");

export async function load(opts: { hidden?: boolean; desktop?: boolean } = {}) {
  vi.resetModules();
  doc = Object.assign(new EventTarget(), { hidden: opts.hidden ?? false });
  tab = { opener: "the app", location: { href: "" }, close: vi.fn() };
  harness = { link: new FakeLink(), access: "full", room: "room", connect: vi.fn(async () => new FakeLink()) };
  win = Object.assign(new EventTarget(), { open: vi.fn(() => tab), __harness: harness }, opts.desktop ? { __TAURI_INTERNALS__: {} } : {});
  loc = { protocol: "https:", hash: "", pathname: "/m/room/", search: "?x=1", href: "", reload: vi.fn() };
  const store = new Map<string, string>([["phoneWelcomeDone", "1"]]);
  vi.stubGlobal("window", win);
  vi.stubGlobal("document", doc);
  vi.stubGlobal("location", loc);
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
    removeItem: (k: string) => void store.delete(k),
  });
  vi.stubGlobal("navigator", { onLine: true, userAgent: "test" });
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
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
  reply("ping", { status: 502 });
  const retry = hold("ping");
  await t.checkConnection();
  await wait(10_000);
  expect(t.connection.reachable()).toBe(false);
  return retry;
}

export async function openTerminal(id = "t1", output = { onmessage: vi.fn() }) {
  const opened = t.invoke("open_terminal", { id, session: `session-${id}`, rows: 24, cols: 80, onOutput: output });
  stream().open();
  await opened;
  return stream();
}

beforeEach(() => {
  vi.useFakeTimers({ now: T0 });
  queues = new Map();
  requestMock.mockClear();
  FakeStream.all = [];
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
