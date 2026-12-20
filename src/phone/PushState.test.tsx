import { cleanup, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { Handler, Browser, subscription, pushApi, calls, pushStatus, load, settle, IPHONE, IPAD, MAC } from "./phone.helpers";

// Whether the Mac answered, as the welcome steps read it through transport's `connection`. The phone build is the one
// that keeps Chrome's install prompt, so isRemote is on here; invoke stays Tauri's mocked one.
const mac = vi.hoisted(() => ({ reachable: true, listeners: new Set<() => void>() }));

vi.mock("../transport", async (original) => ({
  ...(await original<typeof import("../transport")>()),
  isRemote: true,
  connection: {
    reachable: () => mac.reachable,
    subscribe: (l: () => void) => (mac.listeners.add(l), () => void mac.listeners.delete(l)),
  },
}));

beforeEach(() => {
  mac.reachable = true;
});

// ---------------------------------------------------------------------------------------------------------------------
// pushState, through PhoneNotifications' status line

async function notificationStatus(browser: Browser, over: Record<string, Handler> = {}) {
  cleanup();
  const { PhoneNotifications } = await load(browser, over);
  render(<PhoneNotifications />);
  await settle();
  return screen.getByRole("status").textContent;
}

test("a page that is not a secure context asks to be opened from a pairing link", async () => {
  pushApi();
  expect(await notificationStatus({ secure: false })).toMatch(/^Notifications need an https:\/\/ page. Open Harness from a pairing link/);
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
