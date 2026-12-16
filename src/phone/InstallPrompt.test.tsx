import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { WELCOME_KEY, pushApi, load, settle, button, title, installEvent, welcome } from "./phone.helpers";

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
