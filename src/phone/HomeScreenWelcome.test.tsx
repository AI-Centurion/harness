import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { WELCOME_KEY, subscription, pushApi, pushStatus, settle, button, title, installEvent, IPHONE, MAC, welcome } from "./phone.helpers";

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
