import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { Subscription, subscription, pushApi, backend, calls, fail, pushStatus, settle, button, MAC, notifications } from "./phone.helpers";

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
