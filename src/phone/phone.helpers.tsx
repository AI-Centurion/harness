import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, vi } from "vitest";

export type Handler = (args: any) => unknown;

export const WELCOME_KEY = "phoneWelcomeDone";

// ---------------------------------------------------------------------------------------------------------------------
// The browser

export type Browser = { ua?: string; touch?: number; displayStandalone?: boolean; navStandalone?: boolean; secure?: boolean };

export type Subscription = { endpoint: string; toJSON: () => unknown; unsubscribe: ReturnType<typeof vi.fn> };

export const subscription = (endpoint = "https://push.example/old"): Subscription => ({
  endpoint,
  toJSON: () => ({ endpoint, keys: { p256dh: "the-p256dh", auth: "the-auth" } }),
  unsubscribe: vi.fn(async () => true),
});

// The Push API: a service worker whose push manager holds `existing`, and Notification at `permission`, which a
// permission request turns into `answer`.
export function pushApi(opts: { permission?: NotificationPermission; answer?: () => Promise<NotificationPermission>; existing?: Subscription | null; failGet?: boolean } = {}) {
  let existing = opts.existing ?? null;
  const manager = {
    getSubscription: vi.fn(async () => {
      if (opts.failGet) throw "no service worker";
      return existing;
    }),
    subscribe: vi.fn(async () => (existing = subscription("https://push.example/new"))),
  };
  Object.defineProperty(navigator, "serviceWorker", { configurable: true, value: { ready: Promise.resolve({ pushManager: manager }) } });
  vi.stubGlobal("PushManager", class {});
  const notification = {
    permission: opts.permission ?? "default",
    requestPermission: vi.fn(async () => (notification.permission = await (opts.answer ?? (async () => "granted"))())),
  };
  vi.stubGlobal("Notification", notification);
  return { manager, notification };
}

// ---------------------------------------------------------------------------------------------------------------------
// The back end

export let handlers: Record<string, Handler> = {};

export let core: typeof import("@tauri-apps/api/core");

export function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(core.invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof core.invoke);
}

export const calls = (cmd: string) => vi.mocked(core.invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

export const fail = (message: string) => () => {
  throw message;
};

// A promise the test settles by hand, for what shows while a call is still running.
export function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((res) => (resolve = res));
  return { promise, resolve };
}

// push_status: the server key when asked with no endpoint, else whether that endpoint is subscribed.
export const pushStatus = (subscribed: boolean) => (a: { endpoint: string | null }) => (a.endpoint ? { subscribed } : { key: [1, 2, 3] });

// Imports phone.tsx afresh as `browser` describes, with the back end answering from `over`.
export async function load(browser: Browser = {}, over: Record<string, Handler> = {}) {
  const set = (name: string, value: unknown) => value !== undefined && Object.defineProperty(navigator, name, { configurable: true, value });
  set("userAgent", browser.ua ?? "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36");
  set("maxTouchPoints", browser.touch);
  set("standalone", browser.navStandalone);
  vi.stubGlobal("isSecureContext", browser.secure ?? true);
  vi.stubGlobal("matchMedia", (q: string) => ({ matches: q === "(display-mode: standalone)" && !!browser.displayStandalone }));
  vi.resetModules();
  core = await import("@tauri-apps/api/core");
  backend(over);
  return await import("../phone");
}

export const settle = () => act(async () => {});

export const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

export const dialog = () => document.querySelector("dialog") as HTMLDialogElement;

export const title = () => screen.getByRole("heading", { level: 2 });

export const installEvent = (outcome = "accepted") =>
  Object.assign(new Event("beforeinstallprompt", { cancelable: true }), { prompt: vi.fn(async () => ({ outcome })) });

beforeEach(() => {
  localStorage.clear();
  // jsdom has no modal dialogs; close fires `close` as a browser does.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

afterEach(() => {
  for (const name of ["userAgent", "maxTouchPoints", "standalone", "serviceWorker"]) delete (navigator as unknown as Record<string, unknown>)[name];
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.restoreAllMocks();
});

export const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile Safari/604.1";

export const IPAD = "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile Safari/604.1";

export const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/18.0 Safari/605.1.15";

// ---------------------------------------------------------------------------------------------------------------------
// PhoneNotifications, turnOnPush and phoneLabel

export async function notifications(browser: Browser = {}, over: Record<string, Handler> = {}) {
  cleanup();
  const { PhoneNotifications } = await load(browser, over);
  render(<PhoneNotifications />);
  await settle();
}

// ---------------------------------------------------------------------------------------------------------------------
// PhoneWelcome

export async function welcome(browser: Browser = {}, over: Record<string, Handler> = {}) {
  const phone = await load(browser, over);
  const view = render(<phone.PhoneWelcome />);
  await settle();
  return view;
}

export type RemoteStatus = { on: boolean; url: string | null; https_url: string | null; https_error: string | null; token: string; error: string | null };

export const status = (over: Partial<RemoteStatus> = {}): RemoteStatus => ({
  on: true,
  url: "http://mac.tail.ts.net:4000",
  https_url: "https://mac.tail.ts.net",
  https_error: null,
  token: "0123456789abcdef0123456789abcdef",
  error: null,
  ...over,
});

export const phone = (id: number, label: string) => ({ id, label, added_at: "2026-12-01T12:00:00Z" });
