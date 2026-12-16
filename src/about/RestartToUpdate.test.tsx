import { act, fireEvent, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { checkConnection } from "../transport";
import { backend, calls, fail, later, button, popover, AVAILABLE, NOTES, versionLine } from "./about.helpers";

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

// ---------------------------------------------------------------------------------------------------------------------
// RestartToUpdate

test("a click starts the upgrade and the button waits", async () => {
  const run = later();
  backend({ restart_to_update: () => run.promise });
  await versionLine({ ...AVAILABLE, notes: NOTES });
  fireEvent.click(button("Update to 1.1.0 and restart"));
  expect(calls("restart_to_update")).toEqual([["restart_to_update"]]);
  const b = document.querySelector(".update-restart") as HTMLButtonElement;
  expect(b.textContent).toBe("Downloading…");
  expect(b.disabled).toBe(true);
  expect(b.getAttribute("aria-describedby")).toBeNull();
  expect(popover()).toBeNull();
});

test("on the Mac, a failed upgrade frees the button again", async () => {
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button("Update to 1.1.0 and restart"));
  await waitFor(() => expect(button("Update to 1.1.0 and restart").disabled).toBe(false));
  expect(checkConnection).not.toHaveBeenCalled();
});

test("on the phone, a failed upgrade frees the button when the Mac still answers", async () => {
  env.remote = true;
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button(/^Update Harness on your Mac/));
  await waitFor(() => expect(button(/^Update Harness on your Mac/).disabled).toBe(false));
  expect(checkConnection).toHaveBeenCalledWith("update button");
});

test("on the phone, the button keeps waiting when the Mac went away during the upgrade", async () => {
  env.remote = true;
  env.reachable = false;
  backend({ restart_to_update: fail("no") });
  await versionLine(AVAILABLE);
  fireEvent.click(button(/^Update Harness on your Mac/));
  await waitFor(() => expect(checkConnection).toHaveBeenCalledWith("update button"));
  await act(async () => {});
  expect((document.querySelector(".update-restart") as HTMLButtonElement).disabled).toBe(true);
});
