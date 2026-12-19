import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { Updates } from "../about";
import { backend, calls, fail, setHidden, button, status, popover, Status, report, AVAILABLE, NOTES, versionLine } from "./about.helpers";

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
// Updates

test("shows nothing until the first update report arrives", () => {
  backend({});
  const { container } = render(<Updates />);
  expect(container.innerHTML).toBe("");
  expect(calls("update_status")).toHaveLength(1);
});

test("the plus button after the version shows only when given and asks for a feature request", async () => {
  await versionLine({ state: "up_to_date" });
  expect(screen.queryByRole("button", { name: "Request a feature" })).toBeNull();
  const requestFeature = vi.fn();
  backend({ update_status: () => report({ state: "up_to_date" }) });
  render(<Updates requestFeature={requestFeature} />);
  fireEvent.click(await screen.findByRole("button", { name: "Request a feature" }));
  expect(requestFeature).toHaveBeenCalledOnce();
});

test("up to date: the version, no upgrade button, and the state read out only", async () => {
  await versionLine({ state: "up_to_date" });
  expect(status().textContent).toBe("Up to date");
  expect(status().className).toBe("sr-only");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("false");
  expect(button("About Harness 1.0.0").className).toBe("about-open");
  expect(button("About Harness 1.0.0").textContent).toBe("Harness 1.0.0");
  expect(document.querySelector(".update-restart")).toBeNull();
});

test.each(["dev", "unchecked"])("%s: the status says nothing", async (state) => {
  await versionLine({ state });
  expect(status().textContent).toBe("");
  expect(document.querySelector(".update-restart")).toBeNull();
});

test("available on the Mac: an upgrade button with the new version", async () => {
  await versionLine(AVAILABLE);
  expect(status().textContent).toBe("Version 1.1.0 is available");
  const b = button("Update to 1.1.0 and restart");
  expect(b.textContent).toBe("↑ 1.1.0");
  expect(b.disabled).toBe(false);
  expect(b.getAttribute("style")).toBeNull();
  expect(b.getAttribute("aria-describedby")).toBeNull();
  expect(popover()).toBeNull();
  expect(screen.queryByRole("button", { name: /What's new/ })).toBeNull();
});

test("available on the phone: the button and status name the Mac", async () => {
  env.remote = true;
  await versionLine(AVAILABLE);
  expect(status().textContent).toBe("Version 1.1.0 is available for your Mac");
  expect(button("Update Harness on your Mac to 1.1.0 and restart")).toBeTruthy();
});

test("a failed upgrade shows its reason on the version line", async () => {
  await versionLine({ ...AVAILABLE, failed: "disk full" });
  expect(status().textContent).toBe("Could not update: disk full");
  expect(status().className).toBe("update-failed");
});

test("an upgrade whose download is not uploaded yet says so on the version line, not as a failure", async () => {
  await versionLine({ ...AVAILABLE, waiting: "The download of version 1.1.0 for this Mac is not ready yet. Try again in a minute." });
  expect(status().textContent).toBe("The download of version 1.1.0 for this Mac is not ready yet. Try again in a minute.");
  expect(status().className).toBe("update-waiting");
  expect(button("Update to 1.1.0 and restart").disabled).toBe(false);
});

test("updating: the button fills with the download's progress and the line is busy", async () => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 25, size: 100 });
  expect(status().textContent).toBe("Downloading 1.1.0…");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("true");
  expect(button(/About Harness/).className).toBe("about-open busy");
  const b = document.querySelector(".update-restart") as HTMLButtonElement;
  expect(b.textContent).toBe("Downloading…");
  expect(b.disabled).toBe(true);
  expect(b.getAttribute("aria-label")).toBeNull();
  expect(b.style.getPropertyValue("--progress")).toBe("25%");
});

test("updating: the fill stops at 100% when more than the listed size arrives", async () => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 300, size: 100 });
  expect((document.querySelector(".update-restart") as HTMLElement).style.getPropertyValue("--progress")).toBe("100%");
});

test.each([null, 0])("updating with size %s: the button has no fill", async (size) => {
  await versionLine({ state: "updating", version: "1.1.0", downloaded: 5, size });
  expect(document.querySelector(".update-restart")!.getAttribute("style")).toBeNull();
});

test("restarting: the button and status say so", async () => {
  await versionLine({ state: "restarting", version: "1.1.0" });
  expect(status().textContent).toBe("Restarting into 1.1.0…");
  expect(document.querySelector(".update-restart")!.textContent).toBe("Restarting…");
  expect(document.querySelector(".version")!.getAttribute("aria-busy")).toBe("true");
});

test("polls every 2 seconds, every half second while downloading, and not while hidden", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  let s: Status = { state: "up_to_date" };
  backend({ update_status: () => report(s), health: () => [] });
  const { unmount } = render(<Updates />);
  await screen.findByText("Up to date");
  expect(calls("update_status")).toHaveLength(1);
  await act(async () => vi.advanceTimersByTime(1999));
  expect(calls("update_status")).toHaveLength(1);
  s = { state: "updating", version: "1.1.0", downloaded: 0, size: null };
  await act(async () => vi.advanceTimersByTime(1));
  await screen.findByText("Downloading 1.1.0…");
  // The interval restarts at the faster rate, with one load straight away.
  expect(calls("update_status")).toHaveLength(3);
  await act(async () => vi.advanceTimersByTime(500));
  expect(calls("update_status")).toHaveLength(4);
  setHidden(true);
  await act(async () => vi.advanceTimersByTime(500));
  expect(calls("update_status")).toHaveLength(4);
  unmount();
  setHidden(false);
  await act(async () => vi.advanceTimersByTime(5000));
  expect(calls("update_status")).toHaveLength(4);
});

test("a failed poll keeps the last report", async () => {
  let ok = true;
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  backend({ update_status: () => (ok ? report({ state: "up_to_date" }) : fail("offline")()), health: () => [] });
  render(<Updates />);
  await screen.findByText("Up to date");
  ok = false;
  await act(async () => vi.advanceTimersByTime(2000));
  expect(calls("update_status")).toHaveLength(2);
  expect(status().textContent).toBe("Up to date");
});

test("a newer version replaces the upgrade button, starting it afresh", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  let s: Status = { ...AVAILABLE, notes: NOTES };
  backend({ update_status: () => report(s), health: () => [], restart_to_update: () => new Promise(() => {}) });
  render(<Updates />);
  fireEvent.click(await screen.findByRole("button", { name: "Update to 1.1.0 and restart" }));
  expect(document.querySelector(".update-restart")!.textContent).toBe("Downloading…");
  s = { ...AVAILABLE, version: "1.2.0" };
  await act(async () => vi.advanceTimersByTime(2000));
  expect(button("Update to 1.2.0 and restart").disabled).toBe(false);
});
