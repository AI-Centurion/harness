// The phone's welcome steps, its notification status and the Mac's Pair phone dialog (phone.tsx), rendered with
// Tauri's back end mocked and the browser's push APIs faked: what each shows, and what its buttons ask the back end.
// phone.tsx reads the user agent and display mode once, at import, so every test imports it afresh after setting them.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

type Handler = (args: any) => unknown;

// Whether the Mac answered, as the welcome steps read it through transport's `connection`. The phone build is the one
// that keeps Chrome's install prompt, so isRemote is on here; invoke stays Tauri's mocked one.
const mac = vi.hoisted(() => ({ reachable: true, listeners: new Set<() => void>() }));
vi.mock("./transport", async (original) => ({
  ...(await original<typeof import("./transport")>()),
  isRemote: true,
  connection: {
    reachable: () => mac.reachable,
    subscribe: (l: () => void) => (mac.listeners.add(l), () => void mac.listeners.delete(l)),
  },
}));
function setReachable(on: boolean) {
  mac.reachable = on;
  act(() => mac.listeners.forEach((l) => l()));
}

const WELCOME_KEY = "phoneWelcomeDone";

// ---------------------------------------------------------------------------------------------------------------------
// The browser

type Browser = { ua?: string; touch?: number; displayStandalone?: boolean; navStandalone?: boolean; secure?: boolean };

type Subscription = { endpoint: string; toJSON: () => unknown; unsubscribe: ReturnType<typeof vi.fn> };
const subscription = (endpoint = "https://push.example/old"): Subscription => ({
  endpoint,
  toJSON: () => ({ endpoint, keys: { p256dh: "the-p256dh", auth: "the-auth" } }),
  unsubscribe: vi.fn(async () => true),
});

// The Push API: a service worker whose push manager holds `existing`, and Notification at `permission`, which a
// permission request turns into `answer`.
function pushApi(opts: { permission?: NotificationPermission; answer?: () => Promise<NotificationPermission>; existing?: Subscription | null; failGet?: boolean } = {}) {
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

let handlers: Record<string, Handler> = {};
let core: typeof import("@tauri-apps/api/core");
function backend(over: Record<string, Handler> = {}) {
  handlers = over;
  vi.mocked(core.invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof core.invoke);
}
const calls = (cmd: string) => vi.mocked(core.invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const fail = (message: string) => () => {
  throw message;
};
// A promise the test settles by hand, for what shows while a call is still running.
function later<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((res) => (resolve = res));
  return { promise, resolve };
}
// push_status: the server key when asked with no endpoint, else whether that endpoint is subscribed.
const pushStatus = (subscribed: boolean) => (a: { endpoint: string | null }) => (a.endpoint ? { subscribed } : { key: [1, 2, 3] });

// Imports phone.tsx afresh as `browser` describes, with the back end answering from `over`.
async function load(browser: Browser = {}, over: Record<string, Handler> = {}) {
  const set = (name: string, value: unknown) => value !== undefined && Object.defineProperty(navigator, name, { configurable: true, value });
  set("userAgent", browser.ua ?? "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36");
  set("maxTouchPoints", browser.touch);
  set("standalone", browser.navStandalone);
  vi.stubGlobal("isSecureContext", browser.secure ?? true);
  vi.stubGlobal("matchMedia", (q: string) => ({ matches: q === "(display-mode: standalone)" && !!browser.displayStandalone }));
  vi.resetModules();
  core = await import("@tauri-apps/api/core");
  backend(over);
  return await import("./phone");
}

const settle = () => act(async () => {});
const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
const dialog = () => document.querySelector("dialog") as HTMLDialogElement;
const title = () => screen.getByRole("heading", { level: 2 });
const installEvent = (outcome = "accepted") =>
  Object.assign(new Event("beforeinstallprompt", { cancelable: true }), { prompt: vi.fn(async () => ({ outcome })) });

beforeEach(() => {
  mac.reachable = true;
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

const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile Safari/604.1";
const IPAD = "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile Safari/604.1";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/18.0 Safari/605.1.15";

// ---------------------------------------------------------------------------------------------------------------------
// pushState, through PhoneNotifications' status line

async function notificationStatus(browser: Browser, over: Record<string, Handler> = {}) {
  cleanup();
  const { PhoneNotifications } = await load(browser, over);
  render(<PhoneNotifications />);
  await settle();
  return screen.getByRole("status").textContent;
}

test("a page that is not a secure context asks for the https address", async () => {
  pushApi();
  expect(await notificationStatus({ secure: false })).toMatch(/^Notifications need Harness's https:\/\/ address/);
});

test("an iPhone or iPad browser tab is asked to add Harness to the Home Screen first", async () => {
  pushApi();
  expect(await notificationStatus({ ua: IPHONE })).toMatch(/^To get notifications on an iPhone, first add Harness/);
});

test("an iPad that says it is a Mac, by its touch screen, is asked to add Harness to the Home Screen", async () => {
  pushApi();
  expect(await notificationStatus({ ua: MAC, touch: 5 })).toMatch(/^To get notifications on an iPhone/);
});

test("a Mac with one touch point or none is not taken for an iPad", async () => {
  pushApi();
  expect(await notificationStatus({ ua: MAC, touch: 1 })).toMatch(/^Get a notification on this phone/);
});

test("an iPhone running Harness from the Home Screen, by display mode or navigator.standalone, can turn notifications on", async () => {
  pushApi();
  expect(await notificationStatus({ ua: IPHONE, displayStandalone: true })).toMatch(/^Get a notification on this phone/);
  pushApi();
  expect(await notificationStatus({ ua: IPAD, navStandalone: true })).toMatch(/^Get a notification on this phone/);
});

test("navigator.standalone counts only when it is true", async () => {
  pushApi();
  expect(await notificationStatus({ ua: IPHONE, navStandalone: false })).toMatch(/^To get notifications on an iPhone/);
});

test("a browser without a service worker, PushManager or Notification cannot show notifications", async () => {
  const unsupported = "This browser cannot show notifications from Harness.";
  expect(await notificationStatus({})).toBe(unsupported);
  pushApi();
  vi.stubGlobal("PushManager", undefined);
  delete (window as unknown as Record<string, unknown>).PushManager;
  expect(await notificationStatus({})).toBe(unsupported);
  pushApi();
  delete (window as unknown as Record<string, unknown>).Notification;
  expect(await notificationStatus({})).toBe(unsupported);
});

test("notifications denied for the page show as blocked", async () => {
  pushApi({ permission: "denied" });
  expect(await notificationStatus({})).toMatch(/^Notifications are blocked for this page/);
});

test("with no subscription in the browser, notifications are off and the Mac is not asked", async () => {
  pushApi({ permission: "granted" });
  expect(await notificationStatus({}, { push_status: pushStatus(true) })).toMatch(/^Get a notification/);
  expect(calls("push_status")).toEqual([]);
});

test("a subscription the Mac knows, with permission granted, shows notifications on", async () => {
  pushApi({ permission: "granted", existing: subscription() });
  expect(await notificationStatus({}, { push_status: pushStatus(true) })).toBe("Notifications are on for this phone.");
  expect(calls("push_status")).toEqual([{ endpoint: "https://push.example/old" }]);
});

test("a subscription the Mac does not know, or no answer from the Mac, shows notifications off", async () => {
  pushApi({ permission: "granted", existing: subscription() });
  expect(await notificationStatus({}, { push_status: pushStatus(false) })).toMatch(/^Get a notification/);
  pushApi({ permission: "granted", existing: subscription() });
  expect(await notificationStatus({})).toMatch(/^Get a notification/);
});

test("a subscription without permission granted shows notifications off", async () => {
  pushApi({ permission: "default", existing: subscription() });
  expect(await notificationStatus({}, { push_status: pushStatus(true) })).toMatch(/^Get a notification/);
});

// ---------------------------------------------------------------------------------------------------------------------
// PhoneNotifications, turnOnPush and phoneLabel

async function notifications(browser: Browser = {}, over: Record<string, Handler> = {}) {
  cleanup();
  const { PhoneNotifications } = await load(browser, over);
  render(<PhoneNotifications />);
  await settle();
}

test("Turn on notifications subscribes this phone, shows them on, and Turn off unsubscribes it at the Mac and in the browser", async () => {
  let subscribed = false;
  const { manager } = pushApi();
  await notifications({}, { push_status: (a: { endpoint: string | null }) => (a.endpoint ? { subscribed } : { key: [9] }), push_subscribe: () => void (subscribed = true) });
  fireEvent.click(button("Turn on notifications"));
  expect(button("Turn on notifications").disabled).toBe(true);
  await settle();
  expect(screen.getByRole("status").textContent).toBe("Notifications are on for this phone.");
  const sub = (await manager.getSubscription.mock.results.at(-1)!.value) as Subscription;
  backend({ push_status: () => ({ subscribed: false }) });
  fireEvent.click(button("Turn off"));
  expect(button("Turn off").disabled).toBe(true);
  await settle();
  expect(calls("push_unsubscribe")).toEqual([{ endpoint: "https://push.example/new" }]);
  expect(sub.unsubscribe).toHaveBeenCalledTimes(1);
  expect(button("Turn on notifications").disabled).toBe(false);
});

test("Turn off with no subscription left in the browser asks nothing of the Mac", async () => {
  const { manager } = pushApi({ permission: "granted", existing: subscription() });
  await notifications({}, { push_status: pushStatus(true) });
  manager.getSubscription.mockResolvedValue(null);
  fireEvent.click(button("Turn off"));
  await settle();
  expect(calls("push_unsubscribe")).toEqual([]);
  expect(screen.getByRole("status").textContent).toMatch(/^Get a notification/);
});

test("an error turning notifications on shows under them, and the next try clears it", async () => {
  pushApi({ answer: fail("Permission request failed") as never });
  await notifications();
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(document.querySelector(".error")?.textContent).toBe("Permission request failed");
  pushApi({ answer: async () => "denied" });
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(document.querySelector(".error")).toBeNull();
  expect(screen.getByRole("status").textContent).toMatch(/^Notifications are blocked/);
});

test("a failed notification check shows its error and counts as off", async () => {
  pushApi({ failGet: true });
  await notifications();
  expect(document.querySelector(".error")?.textContent).toBe("no service worker");
  button("Turn on notifications");
});

test("turning on again reuses the browser's subscription and this phone's device id", async () => {
  const existing = { ...subscription(), toJSON: () => ({ endpoint: "https://push.example/old" }) };
  const { manager } = pushApi({ existing });
  localStorage.setItem("pushDevice", "the-device");
  await notifications({}, { push_status: pushStatus(false) });
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(manager.subscribe).not.toHaveBeenCalled();
  expect(calls("push_subscribe")).toEqual([
    { endpoint: "https://push.example/old", p256dh: undefined, auth: undefined, label: "Android (Chrome)", device: "the-device" },
  ]);
});

test("a new subscription keeps the device id this phone already has", async () => {
  pushApi();
  localStorage.setItem("pushDevice", "the-device");
  await notifications({}, { push_status: pushStatus(false) });
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(calls("push_subscribe")).toMatchObject([{ endpoint: "https://push.example/new", device: "the-device" }]);
  expect(localStorage.getItem("pushDevice")).toBe("the-device");
});

test.each([
  ["Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) CriOS/120 Mobile Safari/604.1", 0, "iPhone (Chrome)"],
  ["Mozilla/5.0 (Android 14; Mobile; rv:120.0) Gecko/120.0 Firefox/120.0", 0, "Android (Firefox)"],
  ["Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) FxiOS/120 Mobile Safari/604.1", 0, "iPad (Firefox)"],
  [MAC, 5, "iPad (Safari)"],
  [MAC, 1, "Phone (Safari)"],
  ["Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101", 0, "Phone (browser)"],
])("a phone with user agent %s and %i touch points is listed on the Mac as %s", async (ua, touch, label) => {
  pushApi();
  await notifications({ ua, touch, displayStandalone: true }, { push_status: pushStatus(false) });
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(calls("push_subscribe")).toMatchObject([{ label }]);
});

// ---------------------------------------------------------------------------------------------------------------------
// PhoneWelcome

async function welcome(browser: Browser = {}, over: Record<string, Handler> = {}) {
  const phone = await load(browser, over);
  const view = render(<phone.PhoneWelcome />);
  await settle();
  return view;
}

test("the welcome steps do not show once done, and do not check notifications", async () => {
  localStorage.setItem(WELCOME_KEY, "1");
  const { manager } = pushApi();
  const { container } = await welcome();
  expect(container.innerHTML).toBe("");
  expect(manager.getSubscription).not.toHaveBeenCalled();
});

test("the welcome steps wait until the notification check answers", async () => {
  const answer = later<null>();
  const { manager } = pushApi();
  manager.getSubscription.mockReturnValue(answer.promise);
  const { container } = await welcome();
  expect(container.innerHTML).toBe("");
  await act(async () => answer.resolve(null));
  expect(title().textContent).toBe("Step 1 of 2Add Harness to your home screen");
});

test("the welcome steps hide while the Mac cannot be reached, and come back once it answers", async () => {
  pushApi();
  mac.reachable = false;
  const { container } = await welcome();
  expect(container.innerHTML).toBe("");
  setReachable(true);
  expect(dialog().open).toBe(true);
  setReachable(false);
  expect(container.innerHTML).toBe("");
});

test("the welcome steps do not show on a page that is not a secure context", async () => {
  pushApi();
  const { container } = await welcome({ secure: false });
  expect(container.innerHTML).toBe("");
});

test("an Android browser without an install prompt goes through both steps, then Not now ends them", async () => {
  pushApi();
  await welcome();
  expect(dialog().open).toBe(true);
  expect(title().textContent).toBe("Step 1 of 2Add Harness to your home screen");
  expect(document.activeElement).not.toBe(title());
  screen.getByText(/^To open Harness from an icon on your home screen, choose Install app/);
  expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Skip", "Next"]);
  fireEvent.click(button("Next"));
  expect(title().textContent).toBe("Step 2 of 2Notifications");
  expect(document.activeElement).toBe(title());
  screen.getByText("You can turn them on or off later in Settings.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Not now", "Turn on notifications"]);
  fireEvent.click(button("Not now"));
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
  expect(document.querySelector("dialog")).toBeNull();
});

test("Skip on the first step ends the welcome steps", async () => {
  pushApi();
  await welcome();
  fireEvent.click(button("Skip"));
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
  expect(document.querySelector("dialog")).toBeNull();
});

test("a failed notification check counts as off", async () => {
  pushApi({ failGet: true });
  await welcome();
  fireEvent.click(button("Next"));
  screen.getByRole("button", { name: "Turn on notifications" });
});

test("Turn on notifications subscribes this phone with the Mac and ends the welcome steps", async () => {
  const answer = later<NotificationPermission>();
  const { manager } = pushApi({ answer: () => answer.promise });
  await welcome({}, { push_status: pushStatus(true) });
  fireEvent.click(button("Next"));
  fireEvent.click(button("Turn on notifications"));
  expect(button("Not now").disabled).toBe(true);
  expect(button("Turn on notifications").disabled).toBe(true);
  await act(async () => answer.resolve("granted"));
  expect(manager.subscribe).toHaveBeenCalledWith({ userVisibleOnly: true, applicationServerKey: new Uint8Array([1, 2, 3]) });
  const device = localStorage.getItem("pushDevice");
  expect(device).toMatch(/^[0-9a-f-]{36}$/);
  expect(calls("push_subscribe")).toEqual([
    { endpoint: "https://push.example/new", p256dh: "the-p256dh", auth: "the-auth", label: "Android (Chrome)", device },
  ]);
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
  expect(document.querySelector("dialog")).toBeNull();
});

test("permission refused while turning on shows the blocked step, whose Done ends the welcome steps", async () => {
  pushApi({ answer: async () => "denied" });
  await welcome({}, { push_status: pushStatus(true) });
  fireEvent.click(button("Next"));
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(calls("push_subscribe")).toEqual([]);
  screen.getByText(/^Notifications are blocked for this page\. Allow them in the phone's settings, then turn them on in Settings/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Done"]);
  fireEvent.click(button("Done"));
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
});

test("a subscription the Mac does not take leaves the notifications step open, ready to try again", async () => {
  pushApi();
  await welcome({}, { push_status: pushStatus(false) });
  fireEvent.click(button("Next"));
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(dialog().open).toBe(true);
  expect(button("Turn on notifications").disabled).toBe(false);
  expect(localStorage.getItem(WELCOME_KEY)).toBeNull();
});

test("an error while turning on shows under the step, and the buttons work again", async () => {
  pushApi({ answer: fail("Permission request failed") as never });
  await welcome();
  fireEvent.click(button("Next"));
  fireEvent.click(button("Turn on notifications"));
  await settle();
  expect(document.querySelector(".error")?.textContent).toBe("Permission request failed");
  expect(button("Turn on notifications").disabled).toBe(false);
  pushApi();
  fireEvent.click(button("Turn on notifications"));
  expect(document.querySelector(".error")).toBeNull();
});

test("notifications blocked already: the second step says so, with only Done", async () => {
  pushApi({ permission: "denied" });
  await welcome();
  fireEvent.click(button("Next"));
  screen.getByText(/^Notifications are blocked for this page/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Done"]);
});

test("an iPhone tab explains Add to Home Screen, offers no Install, and its second step says to finish in the Home Screen app", async () => {
  pushApi();
  await welcome({ ua: IPHONE });
  window.dispatchEvent(installEvent());
  await settle();
  expect(title().textContent).toBe("Step 1 of 2Add Harness to your home screen");
  screen.getByText(/^Harness then opens from an icon on your Home Screen/);
  screen.getByText(/^Tap Add to Home Screen/);
  expect(screen.queryByText(/^To open Harness from an icon/)).toBeNull();
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Skip", "Next"]);
  fireEvent.click(button("Next"));
  expect(title().textContent).toBe("Step 2 of 2Notifications");
  screen.getByText(/^On an iPhone, notifications work only in Harness opened from the Home Screen/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Back", "Done"]);
  fireEvent.click(button("Back"));
  expect(title().textContent).toBe("Step 1 of 2Add Harness to your home screen");
  expect(document.activeElement).toBe(title());
  fireEvent.click(button("Next"));
  fireEvent.click(button("Done"));
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
});

test("an iPad that says it is a Mac gets the Home Screen steps", async () => {
  pushApi();
  await welcome({ ua: MAC, touch: 2 });
  screen.getByText(/^Harness then opens from an icon on your Home Screen/);
});

test("in the Home Screen app with notifications on, or impossible, the welcome steps end without showing", async () => {
  pushApi({ permission: "granted", existing: subscription() });
  const { container } = await welcome({ ua: IPHONE, displayStandalone: true }, { push_status: pushStatus(true) });
  expect(container.innerHTML).toBe("");
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
});

test("in the Home Screen app with notifications unsupported, the welcome steps end without showing", async () => {
  const { container } = await welcome({ displayStandalone: true });
  expect(container.innerHTML).toBe("");
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
});

test("in the Home Screen app with notifications off, the only step is notifications", async () => {
  pushApi();
  await welcome({ ua: IPHONE, displayStandalone: true });
  expect(title().textContent).toBe("Notifications");
  expect(document.activeElement).not.toBe(title());
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Not now", "Turn on notifications"]);
});

test("in a browser tab with notifications on already, the only step is the home screen, and Done ends it", async () => {
  pushApi({ permission: "granted", existing: subscription() });
  await welcome({}, { push_status: pushStatus(true) });
  expect(title().textContent).toBe("Add Harness to your home screen");
  fireEvent.click(button("Done"));
  expect(localStorage.getItem(WELCOME_KEY)).toBe("1");
  expect(document.querySelector("dialog")).toBeNull();
});

test("an install prompt from before the welcome steps drew offers Install, which on acceptance goes to the next step", async () => {
  pushApi();
  const phone = await load();
  const event = installEvent("accepted");
  window.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
  render(<phone.PhoneWelcome />);
  await settle();
  screen.getByText(/^Install Harness on this phone so it opens from an icon/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Skip", "Install", "Next"]);
  fireEvent.click(button("Install"));
  await settle();
  expect(event.prompt).toHaveBeenCalledTimes(1);
  expect(title().textContent).toBe("Step 2 of 2Notifications");
  fireEvent.click(button("Not now"));
  // The prompt was used up: the next welcome steps offer no Install.
  localStorage.removeItem(WELCOME_KEY);
  render(<phone.PhoneWelcome />);
  await settle();
  expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
});

test("an install prompt arriving while the welcome steps show offers Install; dismissing it stays on the step, without Install", async () => {
  pushApi();
  await welcome();
  const event = installEvent("dismissed");
  act(() => void window.dispatchEvent(event));
  fireEvent.click(button("Install"));
  await settle();
  expect(event.prompt).toHaveBeenCalledTimes(1);
  expect(title().textContent).toBe("Step 1 of 2Add Harness to your home screen");
  expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
});

test("once the welcome steps are done, Chrome's install prompt is left alone", async () => {
  pushApi();
  await load();
  localStorage.setItem(WELCOME_KEY, "1");
  const event = installEvent();
  window.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(false);
});

test("closed welcome steps stop listening for the install prompt", async () => {
  pushApi();
  const { unmount } = await welcome();
  unmount();
  const event = installEvent();
  window.dispatchEvent(event);
  expect(event.defaultPrevented).toBe(true);
});

// ---------------------------------------------------------------------------------------------------------------------
// PairPhoneDialog

type RemoteStatus = { on: boolean; url: string | null; https_url: string | null; https_error: string | null; token: string; error: string | null };
const status = (over: Partial<RemoteStatus> = {}): RemoteStatus => ({
  on: true,
  url: "http://mac.tail.ts.net:4000",
  https_url: "https://mac.tail.ts.net",
  https_error: null,
  token: "0123456789abcdef0123456789abcdef",
  error: null,
  ...over,
});
const phone = (id: number, label: string) => ({ id, label, added_at: "2026-12-01T12:00:00Z" });

async function pairDialog(over: Record<string, Handler> = {}) {
  const { PairPhoneDialog } = await load({}, { push_phones: () => [], ...over });
  const onClose = vi.fn();
  const view = render(<PairPhoneDialog onClose={onClose} />);
  await settle();
  return { ...view, onClose };
}
const accessSwitch = () => screen.queryByRole("switch") as HTMLInputElement | null;

test("Pair phone opens as a modal and shows nothing more until the Mac answers", async () => {
  const answer = later<RemoteStatus>();
  await pairDialog({ remote_access: () => answer.promise });
  expect(dialog().open).toBe(true);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Close"]);
  expect(accessSwitch()).toBeNull();
  expect(screen.queryByRole("status")).toBeNull();
});

test("with phone access off, Pair phone offers to turn it on", async () => {
  let on = false;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  expect(accessSwitch()).toBeNull();
  expect(screen.queryByText("Phones getting notifications")).toBeNull();
  fireEvent.click(button("Turn on phone access"));
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: true }]);
  expect(accessSwitch()?.checked).toBe(true);
  expect(screen.queryByRole("button", { name: "Turn on phone access" })).toBeNull();
});

test("with phone access on over HTTPS, Pair phone shows the code, address, token and install hint", async () => {
  await pairDialog({ remote_access: () => status(), push_phones: () => [] });
  const svg = screen.getByRole("img", { name: "QR code for pairing your phone" });
  expect(svg.getAttribute("viewBox")).toMatch(/^0 0 \d+ \d+$/);
  expect(screen.getByText("https://mac.tail.ts.net").tagName).toBe("STRONG");
  expect(screen.getByText("0123456789abcdef0123456789abcdef").tagName).toBe("CODE");
  screen.getByText(/^Android: to keep it on the home screen/);
  expect(screen.queryByRole("status")).toBeNull();
  screen.getByText(/^None\. On the phone, in Harness/);
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Make a new token", "Close"]);
});

test("without HTTPS, Pair phone shows the plain address and says why it cannot be installed", async () => {
  await pairDialog({ remote_access: () => status({ https_url: null, https_error: "Turn on HTTPS certificates in Tailscale." }) });
  screen.getByText("http://mac.tail.ts.net:4000");
  expect(screen.getByRole("status").textContent).toBe("Not HTTPS, so it cannot be installed as an app on the phone. Turn on HTTPS certificates in Tailscale.");
  expect(screen.queryByText(/^Android:/)).toBeNull();
});

test("with no address, Pair phone shows the Mac's error, or that Tailscale is not running", async () => {
  await pairDialog({ remote_access: () => status({ url: null, https_url: null, error: "Tailscale is logged out." }) });
  expect(screen.getByRole("status").textContent).toBe("Tailscale is logged out.");
  expect(screen.queryByRole("img")).toBeNull();
  expect(screen.queryByText("Phones getting notifications")).toBeNull();
  expect(accessSwitch()?.checked).toBe(true);
  cleanup();
  await pairDialog({ remote_access: () => status({ url: null, https_url: null }) });
  expect(screen.getByRole("status").textContent).toBe(
    "Tailscale is not running on this Mac, so the phone cannot connect. Start it; this updates within seconds.",
  );
});

test("the switch turns phone access off", async () => {
  let on = true;
  await pairDialog({ remote_access: () => status({ on }), set_remote_access: (a: { on: boolean }) => status({ on: (on = a.on) }) });
  fireEvent.click(accessSwitch()!);
  await settle();
  expect(calls("set_remote_access")).toEqual([{ on: false }]);
  button("Turn on phone access");
});

test("Make a new token shows the new token", async () => {
  await pairDialog({ remote_access: () => status(), new_remote_token: () => status({ token: "ffffffffffffffffffffffffffffffff" }) });
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(calls("new_remote_token")).toEqual([undefined]);
  screen.getByText("ffffffffffffffffffffffffffffffff");
});

test("phones getting notifications are listed, and Remove takes one off and checks again", async () => {
  let phones = [phone(1, "iPhone (Safari)"), phone(2, "Android (Chrome)")];
  await pairDialog({
    remote_access: () => status(),
    push_phones: () => phones,
    remove_push_phone: (a: { id: number }) => void (phones = phones.filter((p) => p.id !== a.id)),
  });
  const items = screen.getAllByRole("listitem").filter((li) => li.classList.contains("settings-row"));
  expect(items.map((li) => li.querySelector("span")!.textContent)).toEqual([
    `iPhone (Safari), added ${new Date("2026-12-01T12:00:00Z").toLocaleDateString()}`,
    `Android (Chrome), added ${new Date("2026-12-01T12:00:00Z").toLocaleDateString()}`,
  ]);
  const checks = calls("remote_access").length;
  fireEvent.click(button("Remove iPhone (Safari)"));
  await settle();
  expect(calls("remove_push_phone")).toEqual([{ id: 1 }]);
  expect(calls("remote_access").length).toBe(checks + 1);
  expect(screen.queryByRole("button", { name: "Remove iPhone (Safari)" })).toBeNull();
  button("Remove Android (Chrome)");
});

test("a failed call shows its error until the next good answer, and a failed phone list keeps the last one", async () => {
  let failing = true;
  let phonesFail = false;
  await pairDialog({
    remote_access: () => status(),
    push_phones: () => {
      if (phonesFail) throw "no list";
      return [phone(1, "iPhone (Safari)")];
    },
    new_remote_token: () => {
      if (failing) throw "Could not make a token";
      return status();
    },
  });
  phonesFail = true;
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(document.querySelector(".pair > .error")?.textContent).toBe("Could not make a token");
  button("Remove iPhone (Safari)");
  failing = false;
  fireEvent.click(button("Make a new token"));
  await settle();
  expect(document.querySelector(".pair > .error")).toBeNull();
});

test("Pair phone checks again every 5 seconds, and on close stops and gives focus back", async () => {
  const opener = document.createElement("button");
  document.body.append(opener);
  opener.focus();
  const every = vi.spyOn(globalThis, "setInterval");
  const stop = vi.spyOn(globalThis, "clearInterval");
  const { unmount, onClose } = await pairDialog({ remote_access: () => status() });
  expect(calls("remote_access").length).toBe(1);
  const [tick, ms] = every.mock.calls.at(-1)!;
  expect(ms).toBe(5000);
  await act(async () => (tick as () => void)());
  expect(calls("remote_access").length).toBe(2);
  fireEvent.click(button("Close"));
  expect(onClose).toHaveBeenCalledTimes(1);
  opener.blur();
  unmount();
  expect(stop).toHaveBeenCalledWith(every.mock.results.at(-1)!.value);
  expect(document.activeElement).toBe(opener);
  opener.remove();
});

test("a development build says the phone gets the page in dist/; a release build does not", async () => {
  await pairDialog({ remote_access: () => status() });
  screen.getByText(/^This is a development build/);
  cleanup();
  vi.stubEnv("DEV", false);
  await pairDialog({ remote_access: () => status() });
  expect(screen.queryByText(/^This is a development build/)).toBeNull();
});
