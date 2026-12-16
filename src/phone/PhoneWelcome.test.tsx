import { act, fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { WELCOME_KEY, pushApi, calls, fail, later, pushStatus, settle, button, dialog, title, welcome } from "./phone.helpers";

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

function setReachable(on: boolean) {
  mac.reachable = on;
  act(() => mac.listeners.forEach((l) => l()));
}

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
