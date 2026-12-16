import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { checkConnection } from "../transport";
import { backend, calls, fail, button, about, openAbout } from "./about.helpers";

// isRemote is read through a getter so each test can switch between the Mac and the phone.
const env = vi.hoisted(() => ({ remote: false, reachable: true }));

vi.mock("../transport", () => ({
  get isRemote() {
    return env.remote;
  },
  invoke: vi.fn(),
  poll: vi.fn(),
  checkConnection: vi.fn(async () => {}),
  connection: { reachable: () => env.reachable },
}));

beforeEach(() => {
  env.remote = false;
  env.reachable = true;
});

test("Close closes the dialog and gives focus back to the version", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  const opener = await openAbout();
  fireEvent.click(button("Close"));
  expect(about()).toBeNull();
  expect(document.activeElement).toBe(opener);
});

test("Restart restarts Harness and waits", async () => {
  backend({ release_history: () => new Promise(() => {}), restart_app: () => new Promise(() => {}) });
  await openAbout();
  const restart = button("Restart Harness");
  expect(restart.disabled).toBe(false);
  fireEvent.click(restart);
  expect(calls("restart_app")).toEqual([["restart_app"]]);
  expect(restart.textContent).toBe("Restarting…");
  expect(restart.disabled).toBe(true);
});

test("on the Mac, a failed restart says why and frees the button", async () => {
  let n = 0;
  backend({ release_history: () => new Promise(() => {}), restart_app: () => (n++ ? new Promise(() => {}) : fail("denied")()) });
  await openAbout();
  fireEvent.click(button("Restart Harness"));
  expect(await screen.findByText("Could not restart: denied")).toBeTruthy();
  expect(button("Restart Harness").textContent).toBe("Restart");
  expect(button("Restart Harness").disabled).toBe(false);
  expect(checkConnection).not.toHaveBeenCalled();
  // A second try clears the old error.
  fireEvent.click(button("Restart Harness"));
  expect(screen.queryByText(/Could not restart/)).toBeNull();
});

test("on the phone, a failed restart says why when the Mac still answers", async () => {
  env.remote = true;
  backend({ release_history: () => new Promise(() => {}), restart_app: fail("denied") });
  await openAbout();
  fireEvent.click(button("Restart Harness on your Mac"));
  expect(await screen.findByText("Could not restart: denied")).toBeTruthy();
  expect(checkConnection).toHaveBeenCalledWith("restart button");
});

test("on the phone, Restart keeps waiting when the Mac went away", async () => {
  env.remote = true;
  env.reachable = false;
  backend({ release_history: () => new Promise(() => {}), restart_app: fail("cut off") });
  await openAbout();
  fireEvent.click(button("Restart Harness on your Mac"));
  await waitFor(() => expect(checkConnection).toHaveBeenCalledWith("restart button"));
  await act(async () => {});
  expect(screen.queryByText(/Could not restart/)).toBeNull();
  expect(button("Restart Harness on your Mac").textContent).toBe("Restarting…");
});

test("Restart is off while an update is under way", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  await openAbout({ state: "updating", version: "1.1.0", downloaded: 0, size: null });
  expect(button("Restart Harness").disabled).toBe(true);
});
